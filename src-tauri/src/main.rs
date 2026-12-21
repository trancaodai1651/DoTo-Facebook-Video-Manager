#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod access;
mod accounts;
mod commands;
mod db;
mod graph;
mod insights;
mod plan;
#[cfg(all(feature = "localhost", windows))]
mod profile;
mod queue;
mod quota;
#[cfg(test)]
mod quota_tests;
mod rate;
mod report;
mod scanner;
mod telemetry;
#[cfg(test)]
mod tests;
mod updates;
#[cfg(all(feature = "localhost", windows))]
mod web;
use anyhow::{anyhow, bail, ensure, Context, Result};
use db::{audit, config, one, rows};
use graph::{numeric, Fault, MetaGraphClient};
use quota::ContextKey;
#[cfg(test)]
use rate::gate;
use rate::{backoff, Config, Usage};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicI64, Ordering},
        Arc, Mutex, MutexGuard,
    },
};
use tauri::{Emitter, Manager};
#[cfg(test)]
tokio::task_local! {static TEST_TIME: std::cell::Cell<i64>;}
fn now() -> i64 {
    #[cfg(test)]
    if let Ok(t) = TEST_TIME.try_with(|t| t.get()) {
        return t;
    }
    chrono::Utc::now().timestamp()
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn n(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}
struct App {
    conn: Mutex<Connection>,
    session: String,
    notices: Mutex<HashMap<&'static str, i64>>,
    wake: tokio::sync::Notify,
    graph: MetaGraphClient,
    memory: Mutex<HashMap<String, zeroize::Zeroizing<String>>>,
    busy: AtomicBool,
    handle: Option<tauri::AppHandle>,
    serial: tokio::sync::Mutex<()>,
    access: Option<access::Access>,
    task: AtomicI64,
}
impl App {
    fn new(mut conn: Connection, handle: Option<tauri::AppHandle>) -> Result<Self> {
        db::migrate(&mut conn)?;
        Self::from_connection(conn, handle)
    }
    fn from_connection(conn: Connection, handle: Option<tauri::AppHandle>) -> Result<Self> {
        let access = if handle.is_some() && !diagnostic() {
            Some(access::Access::new(&conn)?)
        } else {
            None
        };
        Ok(Self {
            conn: Mutex::new(conn),
            session: uuid::Uuid::new_v4().to_string(),
            notices: Mutex::default(),
            wake: tokio::sync::Notify::new(),
            graph: MetaGraphClient::new()?,
            memory: Mutex::default(),
            busy: AtomicBool::new(false),
            handle,
            serial: tokio::sync::Mutex::new(()),
            access,
            task: AtomicI64::new(0),
        })
    }
    fn db(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().expect("SQLite lock")
    }
    fn changed(&self) {
        if let Some(handle) = &self.handle {
            let _ = handle.emit("changed", ());
        }
    }
    async fn wait_until(&self, due: i64) {
        #[cfg(test)]
        if TEST_TIME.try_with(|t| t.set(t.get().max(due))).is_ok() {
            tokio::task::yield_now().await;
            return;
        }
        let seconds = (due - now()).clamp(1, 86400) as u64;
        tokio::select! {_ = tokio::time::sleep(std::time::Duration::from_secs(seconds))=>{},_ = self.wake.notified()=>{}}
    }
    fn alert(&self, msg: &'static str) {
        let Some(handle) = &self.handle else {
            return;
        };
        {
            let mut map = self.notices.lock().unwrap();
            if map.get(msg).is_some_and(|ts| now() - ts < 60) {
                return;
            }
            map.insert(msg, now());
        }
        if !config(&self.db()).is_ok_and(|c| c.notify) {
            return;
        }
        if let Err(err) = toast(handle, msg) {
            tracing::warn!("Desktop notification unavailable: {err}")
        }
    }
    fn spawn(self: &Arc<Self>, scan: Option<i64>) -> Result<()> {
        self.spawn_work(scan, None)
    }
    fn spawn_work(self: &Arc<Self>, scan: Option<i64>, queue: Option<i64>) -> Result<()> {
        ensure!(!self.busy.swap(true, Ordering::SeqCst), "Đang xử lý tác vụ");
        self.task.store(scan.unwrap_or(-1), Ordering::SeqCst);
        let app = self.clone();
        tauri::async_runtime::spawn(async move {
            let result = if let Some(id) = scan {
                scanner::run(&app, id).await
            } else if queue.is_some() {
                queue::run_scoped(&app, queue).await
            } else {
                queue::run(&app).await
            };
            if let Err(e) = result {
                let db = app.db();
                let msg = safe_error(e);
                if app.access.is_some() {
                    let _ = telemetry::record(&db, "worker", &msg, 0);
                }
                if let Some(id) = scan {
                    let _=db.execute("UPDATE scan_sessions SET status='Partial',error=? WHERE id=? AND status IN ('Running','WaitingRateLimit','WaitingNetwork')",params![msg,id]);
                } else {
                    let _=db.execute_batch("UPDATE deletion_items SET status='NeedsReview' WHERE status='Sending';UPDATE deletion_queues SET status='Paused' WHERE status IN ('Running','WaitingRateLimit','WaitingNetwork','Pending');");
                }
                let _ = audit(&db, "Lỗi tác vụ", msg);
            }
            app.task.store(0, Ordering::SeqCst);
            app.busy.store(false, Ordering::SeqCst);
            app.changed();
            let status = if let Some(id) = scan {
                one(&app.db(), "SELECT status FROM scans WHERE id=?", [id]).ok()
            } else {
                rows(&app.db(),"SELECT status FROM deletion_queues WHERE started IS NOT NULL ORDER BY coalesce(finished,started) DESC,id DESC LIMIT 1",[]).ok().and_then(|mut v|v.pop())
            };
            match status.as_ref().map(|v| s(v, "status")) {
                Some("Completed") if scan.is_none() => app.alert("Đã hoàn thành xử lý hàng đợi."),
                Some("Completed") => app.alert("Đã hoàn thành quét trong phạm vi Meta trả về."),
                Some("CompletedWithErrors") => app.alert("Đợt xử lý đã kết thúc với lỗi."),
                Some("NeedsReview" | "Failed" | "PermissionDenied" | "Partial") => {
                    app.alert("Tác vụ cần được kiểm tra.")
                }
                _ => (),
            }
        });
        Ok(())
    }
}
fn safe_error(e: anyhow::Error) -> String {
    if e.is::<rusqlite::Error>() {
        "[DOTO-STORAGE] Lỗi SQLite. Kiểm tra dung lượng, ID trùng hoặc phiên đang chạy.".into()
    } else if e.is::<serde_json::Error>() {
        "[DOTO-DATA] Dữ liệu không hợp lệ".into()
    } else {
        let message = e.to_string();
        if message.starts_with("[DOTO-") {
            message
        } else {
            format!("[DOTO-OPERATION] {message}")
        }
    }
}
#[cfg(target_os = "windows")]
fn toast(_: &tauri::AppHandle, msg: &str) -> Result<()> {
    use windows::{
        core::HSTRING,
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
    };
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!("<toast><visual><binding template=\"ToastGeneric\"><text>DoTo Facebook Video Manager</text><text>{msg}</text></binding></visual></toast>")))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
        "vn.doto.facebookvideomanager",
    ))?
    .Show(&ToastNotification::CreateToastNotification(&xml)?)?;
    Ok(())
}
#[cfg(target_os = "macos")]
fn toast(app: &tauri::AppHandle, msg: &str) -> Result<()> {
    use tauri_plugin_notification::NotificationExt;
    app.notification()
        .builder()
        .title("DoTo Facebook Video Manager")
        .body(msg)
        .show()?;
    Ok(())
}
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn toast(_: &tauri::AppHandle, _: &str) -> Result<()> {
    Ok(())
}
#[tauri::command]
async fn command(
    state: tauri::State<'_, Arc<App>>,
    op: String,
    arg: Value,
) -> Result<Value, String> {
    commands::dispatch(state.inner(), &op, arg)
        .await
        .map_err(|error| {
            let message = safe_error(error);
            if state.access.as_ref().is_some_and(access::Access::active) {
                state.report_error("app", &message);
            }
            message
        })
}
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn diagnostic() -> bool {
    std::env::args_os().any(|arg| arg == "--self-test")
}
fn main() {
    #[cfg(all(feature = "localhost", windows))]
    if std::env::args_os().any(|arg| arg == "--web") {
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(web::serve())
            .expect("Local web server");
        return;
    }
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_target(false)
        .init();
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_plugin_notification::init());
    builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = if diagnostic() {
                std::env::temp_dir().join(format!("doto-smoke-{}", uuid::Uuid::new_v4()))
            } else {
                app.path().app_local_data_dir()?
            };
            std::fs::create_dir_all(&dir)?;
            app.manage(Arc::new(App::new(
                Connection::open(dir.join("manager.db"))?,
                Some(app.handle().clone()),
            )?));
            if diagnostic() {
                eprintln!("SQLite OK. Initializing webview");
            }
            let win = tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .data_directory(dir.join("WebView2"))
                .visible(!diagnostic())
                .build()?;
            if diagnostic() {
                eprintln!("Webview initialized");
                let h = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(25));
                    h.exit(71);
                });
            } else {
                win.show()?;
                let state = app.state::<Arc<App>>().inner().clone();
                tauri::async_runtime::spawn(async move {
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                        let _ = state.authorize_graph().await;
                        let _ = state.report_device().await;
                    }
                });
            }
            let menu = tauri::menu::MenuBuilder::new(app)
                .text("open", "Mở DoTo")
                .text("hide", "Ẩn cửa sổ")
                .text("quit", "Thoát")
                .build()?;
            tauri::tray::TrayIconBuilder::new()
                .icon(app.default_window_icon().context("Icon")?.clone())
                .tooltip("DoTo Facebook Video Manager")
                .menu(&menu)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show(app),
                    "hide" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.hide();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => (),
                })
                .build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![command])
        .run(tauri::generate_context!())
        .expect("DoTo startup failed");
}
