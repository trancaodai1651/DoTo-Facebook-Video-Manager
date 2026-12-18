use crate::*;
use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS},
    System::Threading::CreateMutexW,
};

const HOST: &str = "127.0.0.1:14731";
const ORIGIN: &str = "http://127.0.0.1:14731";
const APP_ID: &str = "vn.doto.facebookvideomanager";
const PAGES_ORIGIN: &str = "https://trancaodai1651.github.io";
const PAGES_URL: &str = "https://trancaodai1651.github.io/DoTo-Facebook-Video-Manager/";

// Use the same single-instance marker as the installed Tauri app. Only the
// owner may run recovery, change the database, or contact Graph.
struct DesktopLock(usize);
impl DesktopLock {
    fn acquire() -> Result<Option<Self>> {
        let name: Vec<u16> = format!("{APP_ID}-sim").encode_utf16().chain([0]).collect();
        // SAFETY: name is nul-terminated. The returned handle is closed once by Drop.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        let error = unsafe { GetLastError() };
        ensure!(!handle.is_null(), "Không kiểm tra được phiên desktop");
        let lock = Self(handle as usize);
        Ok((error != ERROR_ALREADY_EXISTS).then_some(lock))
    }
}
impl Drop for DesktopLock {
    fn drop(&mut self) {
        // SAFETY: this session owns the handle returned from CreateMutexW.
        unsafe { CloseHandle(self.0 as _) };
    }
}

struct Session {
    id: uuid::Uuid,
    app: Arc<App>,
    _lock: DesktopLock,
    last_seen: std::time::Instant,
}
impl Session {
    fn open(id: uuid::Uuid) -> Result<Self> {
        let path = dirs::data_local_dir()
            .context("LocalAppData")?
            .join(APP_ID)
            .join("manager.db");
        let lock = DesktopLock::acquire()?
            .context("Thoát DoTo desktop từ khay hệ thống rồi tải lại trang.")?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut db = Connection::open(path)?;
        db::migrate(&mut db)?;
        session_tables(&db)?;
        Ok(Self {
            id,
            app: Arc::new(App::from_connection(db, None)?),
            _lock: lock,
            last_seen: std::time::Instant::now(),
        })
    }

    fn pause(&self) -> Result<()> {
        self.app.db().execute_batch(
            "UPDATE scan_sessions SET status='Paused' WHERE status IN ('Running','WaitingNetwork','WaitingRateLimit');
             UPDATE deletion_queues SET status='Paused' WHERE status IN ('Pending','Running','WaitingNetwork','WaitingRateLimit','WaitingToken');",
        )?;
        self.app.wake.notify_one();
        Ok(())
    }
}

// Use the same on-disk rate policy, cooldowns and request ledger as desktop.
// TEMP shadows workspace tables on this connection and lives only in memory.
fn session_tables(db: &Connection) -> Result<()> {
    db.execute_batch("PRAGMA temp_store=MEMORY")?;
    let schema = rows(db,
        "SELECT sql FROM main.sqlite_schema WHERE sql IS NOT NULL AND
         (tbl_name IN ('accounts','pages','token_expiry','scan_sessions','scan_items',
             'scan_outside','cursors','videos','deletion_jobs','deletion_queues','deletion_items','audit_logs','settings')
          OR name IN ('scans','queues')) ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 ELSE 2 END", [])?;
    for definition in schema {
        let sql = s(&definition, "sql");
        let session_sql =
            if sql.starts_with("CREATE INDEX") || sql.starts_with("CREATE UNIQUE INDEX") {
                sql.to_owned()
            } else {
                sql.replacen("CREATE ", "CREATE TEMP ", 1)
            };
        db.execute_batch(&session_sql)?;
    }
    db.execute_batch("INSERT INTO temp.settings SELECT * FROM main.settings")?;
    Ok(())
}

#[derive(Default)]
struct Browser {
    session: Option<Session>,
    ticket: Option<(uuid::Uuid, std::time::Instant)>,
    paired: Option<uuid::Uuid>,
}
type Shared = Arc<tokio::sync::Mutex<Browser>>;

async fn command(
    state: Shared,
    id: uuid::Uuid,
    hosted: bool,
    op: &str,
    mut arg: Value,
) -> Result<Value> {
    let mut browser = state.lock().await;
    if op == "pair" && !hosted {
        let ticket = uuid::Uuid::new_v4();
        browser.ticket = Some((ticket, std::time::Instant::now()));
        return Ok(json!({"url":format!("{PAGES_URL}#pair={ticket}")}));
    }
    if op == "pair" && hosted {
        let (expected, issued) = browser
            .ticket
            .context("Tạo liên kết từ DoTo Web trên máy.")?;
        ensure!(
            issued.elapsed().as_secs() < 120
                && uuid::Uuid::parse_str(s(&arg, "ticket"))? == expected,
            "Liên kết DoTo đã hết hạn. Tạo lại trên localhost."
        );
        browser.ticket = None;
        browser.paired = Some(id);
        return Ok(Value::Null);
    }
    ensure!(
        !hosted || browser.paired == Some(id),
        "Mở lại GitHub Pages từ DoTo Web trên máy."
    );
    ensure!(
        !matches!(op, "open" | "ready"),
        "Thao tác chỉ có trong bản desktop"
    );
    if op == "disconnect" || op == "endSession" {
        if let Some(session) = browser.session.as_ref().filter(|session| session.id == id) {
            session.pause()?;
            session.app.memory.lock().unwrap().clear();
            if !session.app.busy.load(Ordering::SeqCst) {
                browser.session = None;
            }
        }
        if browser.paired == Some(id) {
            browser.paired = None;
        }
        return Ok(Value::Null);
    }
    if browser
        .session
        .as_ref()
        .is_none_or(|session| session.id != id)
    {
        ensure!(
            op == "dashboard" && arg["start"] == true,
            "Phiên đã kết thúc. Tải lại trang."
        );
        if let Some(previous) = browser.session.as_ref() {
            previous.pause()?;
            ensure!(
                !previous.app.busy.load(Ordering::SeqCst),
                "Đang dừng tác vụ của phiên trước. Bấm Thử lại."
            );
        }
        browser.session = None;
        browser.session = Some(Session::open(id)?);
    }
    let session = browser.session.as_mut().unwrap();
    session.last_seen = std::time::Instant::now();
    if op == "profileExport" {
        return crate::profile::download(&session.app.db());
    }
    if op == "profileImport" {
        ensure!(
            !session.app.busy.load(Ordering::SeqCst),
            "Dừng tác vụ trước khi mở hồ sơ"
        );
        return crate::profile::load(&mut session.app.db(), arg);
    }
    if op == "connect" {
        arg["save"] = json!(false);
    }
    if op == "export" {
        let dir = dirs::download_dir()
            .context("Downloads")?
            .join("DoTo Reports");
        return report::export(&session.app.db(), &dir, &arg);
    }
    commands::dispatch(&session.app, op, arg).await
}

async fn ipc(State(state): State<Shared>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let origin = headers.get(header::ORIGIN).and_then(|h| h.to_str().ok());
    if !matches!(origin, Some(ORIGIN | PAGES_ORIGIN))
        || headers.get("x-doto-ipc").and_then(|h| h.to_str().ok()) != Some("1")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(id) = headers
        .get("x-doto-session")
        .and_then(|h| h.to_str().ok())
        .and_then(|v| uuid::Uuid::parse_str(v).ok())
    else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let mut body = body;
    let arg = body["arg"].take();
    match command(state, id, origin == Some(PAGES_ORIGIN), s(&body, "op"), arg).await {
        Ok(value) => Json(value).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(safe_error(e))).into_response(),
    }
}

async fn local_only(req: axum::extract::Request, next: Next) -> Response {
    if req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        != Some(HOST)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let hosted = req.uri().path() == "/ipc"
        && req
            .headers()
            .get(header::ORIGIN)
            .is_some_and(|origin| origin == PAGES_ORIGIN);
    let mut response = if hosted && req.method() == axum::http::Method::OPTIONS {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(req).await
    };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    headers.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    if hosted {
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            PAGES_ORIGIN.parse().unwrap(),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            "POST, OPTIONS".parse().unwrap(),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "Content-Type, X-DoTo-IPC, X-DoTo-Session".parse().unwrap(),
        );
        headers.insert(
            "access-control-allow-private-network",
            "true".parse().unwrap(),
        );
    }
    headers.insert(header::CONTENT_SECURITY_POLICY,
        "default-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; style-src 'self' 'unsafe-inline'; img-src 'self' data: https://*.fbcdn.net https://*.fbsbx.com".parse().unwrap());
    response
}

async fn asset(Path(file): Path<String>) -> Response {
    if !file
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mime = if file.ends_with(".css") {
        "text/css"
    } else if file.ends_with(".js") {
        "text/javascript"
    } else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(format!("assets/{file}")).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, mime)], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

pub async fn serve() -> Result<()> {
    let listener = tokio::net::TcpListener::bind(HOST).await?;
    let html = std::fs::read_to_string("index.html")?;
    let state = Arc::new(tokio::sync::Mutex::new(Browser::default()));
    let cleanup = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            let mut browser = cleanup.lock().await;
            if let Some(session) = browser
                .session
                .as_ref()
                .filter(|s| s.last_seen.elapsed().as_secs() >= 90)
            {
                let _ = session.pause();
                if !session.app.busy.load(Ordering::SeqCst) {
                    browser.session = None;
                    browser.paired = None;
                }
            }
        }
    });
    let routes = Router::new()
        .route("/", get(move || async { axum::response::Html(html) }))
        .route("/assets/{file}", get(asset))
        .route("/ipc", post(ipc))
        .layer(DefaultBodyLimit::max(10 * 1024 * 1024))
        .layer(middleware::from_fn(local_only))
        .with_state(state);
    println!("{ORIGIN}");
    axum::serve(listener, routes).await?;
    Ok(())
}

#[test]
fn web_profiles_round_trip_without_credentials_and_reload_resets_channels() {
    let app = crate::tests::fixture();
    let mut db = app.db();
    let profile = crate::profile::download(&db).unwrap();
    assert!(!profile.to_string().contains("credential"));
    session_tables(&db).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM pages", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM main.pages", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        crate::profile::load(&mut db, profile.clone()).unwrap()["imported"],
        1
    );
    assert_eq!(crate::profile::download(&db).unwrap(), profile);
    assert_eq!(page_key_for_test(&db), ("".into(), 0));
    let mut tampered = profile;
    tampered["pages"][0]["token"] = json!("test-secret");
    assert!(crate::profile::load(&mut db, tampered).is_err());
}

#[cfg(test)]
fn page_key_for_test(db: &Connection) -> (String, i64) {
    db.query_row("SELECT credential,available FROM pages", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
    .unwrap()
}
