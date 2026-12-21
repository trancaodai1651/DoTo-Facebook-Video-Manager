use crate::*;
use tauri_plugin_opener::OpenerExt;
pub async fn dispatch(app: &Arc<App>, op: &str, mut arg: Value) -> Result<Value> {
    if diagnostic() {
        match op {
            "dashboard" => {
                let mut d = db::dashboard(app)?;
                eprintln!("IPC dashboard OK");
                d["diagnostic"] = json!(true);
                return Ok(d);
            }
            "ready" => {
                eprintln!("React ready");
                app.handle.as_ref().context("Desktop")?.exit(0);
                return Ok(Value::Null);
            }
            "accessStatus" => return Ok(Value::Null),
            _ => bail!("Self-test is read only"),
        }
    }
    if let Some(access) = &app.access {
        match op {
            "accessStatus" => return Ok(access.summary()),
            "accessLogin" => {
                let _guard = app.serial.lock().await;
                let username = s(&arg, "username").trim().to_ascii_lowercase();
                let password = match arg["password"].take() {
                    Value::String(password) => zeroize::Zeroizing::new(password),
                    _ => bail!("[DOTO-ADMIN-LOGIN] Hãy nhập mật khẩu."),
                };
                let owner = app.db().query_row(
                    "SELECT (SELECT username FROM workspace_owner LIMIT 1)",
                    [],
                    |r| r.get::<_, Option<String>>(0),
                )?;
                ensure!(
                    owner.as_ref().is_none_or(|name| name == &username),
                    "[DOTO-ADMIN-WORKSPACE] Hồ sơ Fanpage trên máy thuộc tài khoản khác."
                );
                access.login(&username, &password).await?;
                let saved = app.db().execute(
                    "INSERT OR IGNORE INTO workspace_owner VALUES(?)",
                    [&username],
                );
                if let Err(error) = saved {
                    access.logout().await;
                    return Err(error.into());
                }
                app.wake.notify_one();
                return Ok(access.summary());
            }
            "accessLogout" => {
                let _guard = app.serial.lock().await;
                app.db().execute_batch("BEGIN;
                    UPDATE deletion_queues SET status='Paused' WHERE status IN ('Pending','Running','WaitingRateLimit','WaitingNetwork','WaitingToken');
                    UPDATE scan_sessions SET status='Paused' WHERE status IN ('Running','WaitingRateLimit','WaitingNetwork');
                    COMMIT;")?;
                access.logout().await;
                app.wake.notify_one();
                return Ok(access.summary());
            }
            _ if !matches!(
                op,
                "checkUpdate" | "openUpdate" | "skipUpdate" | "installUpdate"
            ) =>
            {
                ensure!(
                    access.active(),
                    "[DOTO-ADMIN-WAIT] Cần tài khoản đang hoạt động để dùng ứng dụng."
                );
            }
            _ => (),
        }
    } else if op == "accessStatus" {
        return Ok(Value::Null);
    }
    let id = n(&arg, "scan");
    let page = s(&arg, "page");
    let offset = n(&arg, "offset").max(0);
    match op {
        "checkUpdate" => {
            app.handle.as_ref().context("Chỉ dùng trên desktop")?;
            return updates::check(app).await;
        }
        "installUpdate" => return updates::install(app, s(&arg, "tag")).await,
        "skipUpdate" | "openUpdate" => {
            let desktop = app.handle.as_ref().context("Chỉ dùng trên desktop")?;
            let tag = s(&arg, "tag");
            let version = updates::parse_version(tag).context("Phiên bản không hợp lệ")?;
            if op == "skipUpdate" {
                updates::skip(&app.db(), &version)?;
            } else {
                desktop
                    .opener()
                    .open_url(updates::release_url(tag), None::<String>)?;
            }
            return Ok(Value::Null);
        }
        "dashboard" => return db::dashboard(app),
        "scanInfo" => return one(&app.db(), &format!("{} WHERE id=?", db::SCAN_INFO), [id]),
        "list" | "ids" => return serde_json::from_value::<plan::Filter>(arg)?.list(&app.db(), op),
        "detail" => return Ok(json!(plan::detail(&app.db(), &arg)?)),
        "history" | "jobs" | "logs" | "queues" => {
            let base = match op {
                "history" => report::HISTORY,
                "jobs" => report::JOBS,
                "queues" => {
                    "SELECT q.*,s.page page_ref FROM queues q JOIN scan_sessions s ON q.scan=s.id WHERE q.confirmed IS NOT NULL ORDER BY job DESC,position"
                }
                _ => "SELECT * FROM audit_logs ORDER BY id DESC",
            };
            return Ok(json!(rows(
                &app.db(),
                &format!("{base} LIMIT 100 OFFSET {offset}"),
                []
            )?));
        }
        "quota" => return insights::dashboard(app, &arg),
        "checkLimit" => return app.check_limit(page, arg["force"] == true).await,
        "defaults" => return Ok(json!(Config::default())),
        "verify" => return app.verify(page).await,
        "open" => {
            let post = s(&arg, "post");
            ensure!(scanner::valid_post(post, page), "Sai ID");
            app.handle.as_ref().context("Desktop")?.opener().open_url(
                format!(
                    "https://www.facebook.com/{page}/posts/{}",
                    post.split_once('_').unwrap().1
                ),
                None::<String>,
            )?;
            return Ok(Value::Null);
        }
        "export" => {
            let h = app.handle.as_ref().context("Desktop")?;
            let dir = h.path().download_dir()?.join("DoTo Reports");
            let path = h.path().app_local_data_dir()?.join("manager.db");
            return tauri::async_runtime::spawn_blocking(move || {
                report::export(
                    &Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?,
                    &dir,
                    &arg,
                )
            })
            .await?;
        }
        _ => (),
    }
    let _guard = app.serial.lock().await;
    if !matches!(op, "scanControl" | "control" | "discard" | "prepare") {
        ensure!(
            !app.busy.load(Ordering::SeqCst),
            "Tạm dừng tác vụ trước khi thao tác"
        )
    }
    match op {
        "settings" => {
            let c: Config = serde_json::from_value(arg)?;
            c.size()?;
            let mut db = app.db();
            let tx = db.transaction()?;
            let content = serde_json::to_string(&c)?;
            tx.execute("UPDATE settings SET value=?", [&content])?;
            tx.execute(
                "INSERT INTO api_quota_policies(created,value) VALUES(?,?)",
                params![now(), content],
            )?;
            quota::apply_threshold(&tx, &c, now())?;
            quota::maintain(&tx, now())?;
            tx.commit()?;
        }
        "checkPost" => return queue::check_post(app, &arg).await,
        "inspectExpiry" => return app.inspect_expiry(arg).await,
        "connect" => {
            let v = app.connect(arg).await?;
            if v["resumed_queues"].as_u64().unwrap_or(0) > 0 {
                app.spawn(None)?;
            }
            app.changed();
            return Ok(v);
        }
        "forget" => app.forget(s(&arg, "account"))?,
        "scan" => {
            let new_id = scanner::start(app, &arg)?;
            app.spawn(Some(new_id))?;
            app.changed();
            return Ok(json!(new_id));
        }
        "scanControl" => {
            let action = s(&arg, "action");
            if action == "resume" {
                ensure!(!app.busy.load(Ordering::SeqCst), "Đang xử lý tác vụ khác");
                let db = app.db();
                ensure!(db.execute("UPDATE scan_sessions SET status='Running',attempts=0,error='',due=0,finished=NULL WHERE id=? AND status IN ('Paused','Partial','WaitingToken','PermissionDenied','NeedsReview')",[id])?==1,"Không thể tiếp tục quét");
                db.execute("DELETE FROM deletion_jobs WHERE confirmed IS NULL", [])?;
                drop(db);
                app.spawn(Some(id))?;
            } else {
                ensure!(matches!(action, "pause" | "cancel"), "Sai thao tác");
                app.db().execute("UPDATE scan_sessions SET status=? WHERE id=? AND status NOT IN ('Completed','Cancelled')",params![if action=="pause"{"Paused"}else{"Cancelled"},id])?;
            }
        }
        "prepare" => {
            ensure!(!app.busy.load(Ordering::SeqCst), "Đang chạy tác vụ");
            return plan::prepare(&mut app.db(), serde_json::from_value(arg)?);
        }
        "discard" => {
            app.db().execute(
                "DELETE FROM deletion_jobs WHERE id=? AND confirmed IS NULL",
                [n(&arg, "job")],
            )?;
        }
        "confirm" => {
            plan::confirm(&mut app.db(), &arg)?;
            app.spawn(None)?;
        }
        "retryChangedPost" => {
            let queue = queue::retry_changed(&mut app.db(), &arg)?;
            app.spawn_work(None, Some(queue))?;
        }
        "control" => {
            let launch = matches!(s(&arg, "action"), "resume" | "all" | "retry");
            if launch {
                ensure!(!app.busy.load(Ordering::SeqCst), "Đang chạy tác vụ")
            }
            queue::control(&mut app.db(), &arg)?;
            if launch {
                app.spawn(None)?
            }
        }
        _ => bail!("Thao tác không hợp lệ"),
    }
    app.wake.notify_one();
    app.changed();
    Ok(Value::Null)
}
