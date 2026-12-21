use crate::*;
use axum::{
    extract::{Request, State},
    http::StatusCode,
    response::IntoResponse,
    routing::any,
    Json, Router,
};
use std::time::Instant;
pub(crate) fn fixture() -> App {
    let app = App::new(Connection::open_in_memory().unwrap(), None).unwrap();
    app.db()
        .execute_batch(
            "INSERT INTO accounts VALUES('page:42','Demo','page','','rev',0,0);
 INSERT INTO pages VALUES('page:42:42','42','Demo','page:42','key',1);
 INSERT INTO scan_sessions(page,start,end,size) VALUES('page:42:42','','',49);",
        )
        .unwrap();
    app.memory
        .lock()
        .unwrap()
        .insert("key".into(), zeroize::Zeroizing::new("private-fake".into()));
    app
}
pub(crate) fn post(i: i64) -> Value {
    json!({"id":format!("42_{i}"),"created_time":"2026-12-17T17:00:00+0000","from":{"id":"42"},"message":format!("Bài {i}"),"status_type":"added_video","attachments":{"data":[{"media_type":"video","type":"video_inline","target":{"id":(1000+i).to_string()}}]}})
}
fn session(app: &App) -> Value {
    one(&app.db(), "SELECT * FROM scans WHERE id=1", []).unwrap()
}
fn ingest(app: &App, v: Value) -> bool {
    let a = session(app);
    scanner::store_page(&mut app.db(), &a, &v).unwrap()
}
pub(crate) fn add(app: &App, count: i64) {
    ingest(
        app,
        json!({"data":(1..=count).map(post).collect::<Vec<_>>() }),
    );
}
fn filter() -> plan::Filter {
    plan::Filter {
        scan: 1,
        ..Default::default()
    }
}
fn prepare(app: &App) -> Value {
    let mut p = plan::prepare(&mut app.db(), filter()).unwrap();
    p["post"] = json!(true);
    p
}
pub(crate) fn enqueue(app: &App) {
    let p = prepare(app);
    plan::confirm(&mut app.db(), &p).unwrap()
}
pub(crate) fn queue_row(app: &App) -> Value {
    one(
        &app.db(),
        "SELECT * FROM queues ORDER BY position LIMIT 1",
        [],
    )
    .unwrap()
}
#[test]
fn split_boundaries() {
    for count in [0, 1, 48, 49, 50, 98, 99, 100, 200, 1000, 10000, 100000] {
        let v = plan::split(count, 49);
        assert_eq!(v.len(), count.div_ceil(49));
        assert_eq!(v.iter().sum::<usize>(), count);
        assert!(v.iter().all(|n| (1..=49).contains(n)));
    }
    assert_eq!(plan::split(200, 49), [49, 49, 49, 49, 4]);
    assert_eq!(plan::split(100, 49), [49, 49, 2]);
    assert!(Config {
        limit: 1,
        ..Default::default()
    }
    .size()
    .is_err());
}
#[test]
fn vn_day_and_empty() {
    let (a, b) = scanner::bounds("2026-12-18", "2026-12-18").unwrap();
    assert_eq!(
        a,
        chrono::DateTime::parse_from_rfc3339("2026-12-17T17:00:00Z")
            .unwrap()
            .timestamp()
    );
    assert_eq!(b - a, 86400);
    assert_eq!(scanner::bounds("", "").unwrap().1, i64::MAX);
    let app = fixture();
    add(&app, 0);
    assert_eq!(session(&app)["found"], 0);
    assert!(plan::prepare(&mut app.db(), filter()).is_err());
}
#[test]
fn cursor_dedup_partial() {
    let app = fixture();
    let v = json!({"data":[post(1),post(1)],"paging":{"next":"https://invalid","cursors":{"after":"cursor"}}});
    assert!(ingest(&app, v.clone()));
    assert!(!ingest(&app, v));
    let a = session(&app);
    assert_eq!(a["duplicates"], 3);
    assert_eq!(a["found"], 1);
    assert_eq!(a["status"], "Partial");
    assert!(plan::prepare(&mut app.db(), filter()).is_err());
    let mut f = filter();
    f.partial = true;
    assert!(plan::prepare(&mut app.db(), f).is_ok());
}
#[test]
fn reject_fake_owner_shared_live_mixed() {
    let mut v = post(1);
    assert!(scanner::parse(&v, "61").is_err());
    v["from"]["id"] = json!("61");
    assert_ne!(scanner::parse(&v, "42").unwrap().unwrap()["reason"], "");
    v = post(2);
    v["status_type"] = json!("shared_story");
    assert_ne!(scanner::parse(&v, "42").unwrap().unwrap()["reason"], "");
    v = post(3);
    v["attachments"]["data"][0]["type"] = json!("video_live");
    assert_ne!(scanner::parse(&v, "42").unwrap().unwrap()["reason"], "");
    v = post(4);
    v["attachments"]["data"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"photo"}));
    assert_ne!(scanner::parse(&v, "42").unwrap().unwrap()["reason"], "");
}
#[test]
fn select_filter_snapshot_and_double_click() {
    let app = fixture();
    add(&app, 200);
    let mut f = filter();
    f.query = "Bài 20".into();
    assert_eq!(plan::prepare(&mut app.db(), f).unwrap()["total"], 2);
    for ids in [vec!["42_1"], vec!["42_2", "42_4"]] {
        let mut f = filter();
        f.selected = ids.iter().map(|x| x.to_string()).collect();
        f.query = "hidden".into();
        let p = plan::prepare(&mut app.db(), f).unwrap();
        assert_eq!(p["total"], ids.len());
    }
    let mut p = prepare(&app);
    assert_eq!(p["sizes"], json!([49, 49, 49, 49, 4]));
    p["page"] = json!("51");
    assert!(plan::confirm(&mut app.db(), &p).is_err());
    p["page"] = json!("42");
    p["post"] = json!(false);
    assert!(plan::confirm(&mut app.db(), &p).is_err());
    p["post"] = json!(true);
    app.db()
        .execute("UPDATE scan_sessions SET status='Running'", [])
        .unwrap();
    ingest(&app, json!({"data":[post(201)]}));
    plan::confirm(&mut app.db(), &p).unwrap();
    assert!(plan::confirm(&mut app.db(), &p).is_err());
    assert_eq!(
        one(
            &app.db(),
            "SELECT count(distinct post) c FROM deletion_items WHERE post!='42_201'",
            []
        )
        .unwrap()["c"],
        200
    );
    let f = filter();
    let v = f.list(&app.db(), "ids").unwrap();
    assert_eq!(v, json!(["42_201"]));
}
#[test]
fn migrate_recover_pause_cancel() {
    let app = fixture();
    add(&app, 100);
    enqueue(&app);
    let mut db = app.db();
    queue::control(&mut db, &json!({"queue":1,"action":"pause"})).unwrap();
    assert_eq!(
        one(&db, "SELECT status FROM queues WHERE id=1", []).unwrap()["status"],
        "Paused"
    );
    queue::control(&mut db, &json!({"queue":1,"action":"all"})).unwrap();
    db.execute_batch("UPDATE deletion_items SET status='Success' WHERE post='42_1';UPDATE deletion_items SET status='Sending' WHERE post='42_2';").unwrap();
    db::migrate(&mut db).unwrap();
    db::migrate(&mut db).unwrap();
    assert_eq!(
        one(
            &db,
            "SELECT status FROM deletion_items WHERE post='42_1'",
            []
        )
        .unwrap()["status"],
        "Success"
    );
    assert_eq!(
        one(
            &db,
            "SELECT status FROM deletion_items WHERE post='42_2'",
            []
        )
        .unwrap()["status"],
        "NeedsReview"
    );
    assert_eq!(
        one(
            &db,
            "SELECT count(*) c FROM queues WHERE status IN ('Pending','Running')",
            []
        )
        .unwrap()["c"],
        0
    );
    let q = one(
        &db,
        "SELECT id FROM queues WHERE status='Paused' LIMIT 1",
        [],
    )
    .unwrap();
    queue::control(&mut db, &json!({"queue":q["id"],"action":"resume"})).unwrap();
    queue::control(&mut db, &json!({"queue":q["id"],"action":"cancel"})).unwrap();
    assert_eq!(
        one(&db, "SELECT pending FROM queues WHERE id=?", [n(&q, "id")]).unwrap()["pending"],
        0
    );
}
#[test]
fn adaptive_and_batch_errors() {
    assert_eq!(
        graph::classify(408, &json!({"error":{"is_transient":true}}), true),
        Err(Fault::Unknown)
    );
    let mut h = reqwest::header::HeaderMap::new();
    h.insert("X-App-Usage", r#"{"call_count":51}"#.parse().unwrap());
    h.insert("X-Page-Usage", r#"{"total_time":78}"#.parse().unwrap());
    h.insert(
        "X-Business-Use-Case-Usage",
        r#"{"42":[{"estimated_time_to_regain_access":9,"total_cputime":97}]}"#
            .parse()
            .unwrap(),
    );
    h.insert("Retry-After", "400".parse().unwrap());
    let c = Config::default();
    let u = Usage::parse(&h, &c);
    assert_eq!(u.peak, Some(97));
    assert_eq!(u.wait, 540);
    assert_eq!([49, 50, 70].map(|x| c.pace(Some(x))), [3, 5, 10]);
    for code in [4, 17, 32, 613, 80001] {
        assert_eq!(
            graph::classify(400, &json!({"error":{"code":code}}), false),
            Err(Fault::Rate)
        )
    }
    let batch = json!([{"code":200,"body":"true"},{"code":403,"body":"{}"}]);
    assert_eq!(graph::classify(200, &batch, true), Err(Fault::Unknown));
    assert_eq!(graph::classify(500, &json!({}), true), Err(Fault::Unknown));
    assert_eq!(
        graph::classify(400, &json!({"error":{"code":100}}), true),
        Err(Fault::Unsupported)
    );
}
#[test]
fn reports() {
    let app = fixture();
    add(&app, 2);
    enqueue(&app);
    let dir = tempfile::tempdir().unwrap();
    for kind in ["videos", "items", "jobs", "scans", "usage", "events"] {
        for fmt in ["csv", "xlsx", "json"] {
            let v = report::export(
                &app.db(),
                dir.path(),
                &json!({"report":kind,"format":fmt,"scan":1}),
            )
            .unwrap();
            let b = std::fs::read(s(&v, "path")).unwrap();
            assert!(!String::from_utf8_lossy(&b).contains("private-fake"));
            match fmt {
                "csv" => assert!(b.starts_with(&[239, 187, 191])),
                "xlsx" => assert!(zip::ZipArchive::new(std::io::Cursor::new(b))
                    .unwrap()
                    .by_name("xl/worksheets/sheet1.xml")
                    .is_ok()),
                _ => assert!(serde_json::from_slice::<Value>(&b).unwrap().is_array()),
            }
        }
    }
    for v in ["=1+1", " +CMD", "\t@bad", "-1"] {
        assert!(report::csv(v).starts_with("\"'"))
    }
}
#[derive(Clone, Default)]
struct Mock {
    mode: Arc<std::sync::atomic::AtomicI32>,
    calls: Arc<Mutex<Vec<String>>>,
}
async fn handler(State(m): State<Mock>, req: Request) -> axum::response::Response {
    let path = req.uri().path().to_string();
    if path == "/debug_token" {
        assert_eq!(req.headers()["authorization"], "Bearer inspector-fake");
        assert_eq!(req.uri().query(), Some("input_token=private-fake"));
        return Json(json!({"data":{"expires_at":1900000000,"data_access_expires_at":1899999000,"is_valid":true}})).into_response();
    }
    assert!(!req.uri().to_string().contains("private-fake"));
    let renewed = req.headers()["authorization"] == "Bearer renewed-fake";
    assert!(renewed || req.headers()["authorization"] == "Bearer private-fake");
    m.calls
        .lock()
        .unwrap()
        .push(format!("{} {}", req.method(), path));
    let mode = m.mode.load(Ordering::SeqCst);
    if path == "/me" {
        assert!(!req.uri().query().unwrap_or_default().contains("category"));
    }
    if mode == 201 && path == "/42/published_posts" {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"error":{"message":"private-fake","code":200,"error_subcode":33}})),
        )
            .into_response();
    }
    if mode == 190 || mode == 200 || mode == 100 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":{"message":"private-fake","code":mode}})),
        )
            .into_response();
    }
    if req.method() == "DELETE" {
        if mode == 191 {
            return (StatusCode::BAD_REQUEST, Json(json!({"error":{"code":190}}))).into_response();
        }
        if mode == 429 {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({"error":{"code":32}})),
            )
                .into_response();
        }
        if mode == 408 {
            return (StatusCode::REQUEST_TIMEOUT, Json(json!({}))).into_response();
        }
        let result = Json(json!({"success":true}));
        if renewed {
            return (
                [(
                    "x-app-usage",
                    r#"{"call_count":1,"total_cputime":1,"total_time":1}"#,
                )],
                result,
            )
                .into_response();
        }
        return result.into_response();
    }
    let mut v = match path.as_str() {
        "/me" => json!({"id":"42","name":"Demo"}),
        "/42/published_posts" if req.uri().query().unwrap_or("").contains("after=abc") => {
            json!({"data":[post(1),post(2)]})
        }
        "/42/published_posts" => {
            json!({"data":[post(1)],"paging":{"next":"https://untrusted.test","cursors":{"after":"abc"}}})
        }
        path if renewed && path.starts_with("/42_") => post(path[4..].parse().unwrap()),
        _ => post(1),
    };
    if mode == 77 && path == "/42_1" {
        v["from"]["id"] = json!("43");
    }
    if renewed {
        return (
            [(
                "x-app-usage",
                r#"{"call_count":1,"total_cputime":1,"total_time":1}"#,
            )],
            Json(v),
        )
            .into_response();
    }
    Json(v).into_response()
}

#[tokio::test]
async fn expiry_uses_meta_metadata_and_reconnect_discards_it() {
    let (app, _) = mock().await;
    app.inspect_expiry(json!({"page":"page:42:42","debugger":"inspector-fake"}))
        .await
        .unwrap();
    let pages = db::dashboard(&app).unwrap()["pages"].clone();
    assert_eq!(pages[0]["expires"], 1900000000);
    assert_eq!(pages[0]["data_expires"], 1899999000);
    assert_eq!(pages[0]["token_valid"], 1);
    assert!(!pages.to_string().contains("inspector-fake"));
    app.connect(json!({"kind":"page","page":"42","token":"renewed-fake"}))
        .await
        .unwrap();
    assert!(db::dashboard(&app).unwrap()["pages"][0]["expires"].is_null());
}

#[tokio::test]
async fn expired_token_stops_before_graph_and_connect_restarts_only_waiting_queues() {
    let (app, mock) = mock().await;
    add(&app, 4);
    app.db().execute_batch("UPDATE settings SET value=json_set(value,'$.limit',2,'$.buffer',1,'$.delay',1,'$.rest',0)").unwrap();
    enqueue(&app);
    queue::control(&mut app.db(), &json!({"queue":3,"action":"pause"})).unwrap();
    queue::control(&mut app.db(), &json!({"queue":4,"action":"cancel"})).unwrap();
    // The Page Token is nominally valid, but its data access has expired.
    app.db()
        .execute(
            "INSERT INTO token_expiry VALUES('page:42:42',?,?,1,?)",
            params![now() + 3600, now() - 1, now()],
        )
        .unwrap();
    queue::run(&app).await.unwrap();
    assert!(mock.calls.lock().unwrap().is_empty());
    let states = || rows(&app.db(), "SELECT id,status FROM queues ORDER BY id", []).unwrap();
    assert_eq!(
        states()
            .iter()
            .map(|r| r["status"].clone())
            .collect::<Vec<_>>(),
        ["WaitingToken", "WaitingToken", "Paused", "Cancelled"]
    );
    let app = Arc::new(app);
    let same = commands::dispatch(
        &app,
        "connect",
        json!({"kind":"page","page":"42","token":"private-fake"}),
    )
    .await
    .unwrap();
    assert_eq!(same["resumed_queues"], 0);
    assert_eq!(queue_row(&app)["status"], "WaitingToken");
    assert!(commands::dispatch(
        &app,
        "connect",
        json!({"kind":"page","page":"99","token":"renewed-fake"})
    )
    .await
    .is_err());
    let result = commands::dispatch(
        &app,
        "connect",
        json!({"kind":"page","page":"42","token":"renewed-fake"}),
    )
    .await
    .unwrap();
    assert_eq!(result["resumed_queues"], 2);
    tokio::time::timeout(std::time::Duration::from_secs(8), async {
        while app.busy.load(Ordering::SeqCst) {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let final_statuses = rows(&app.db(), "SELECT status FROM queues ORDER BY id", []).unwrap();
    assert_eq!(
        final_statuses
            .into_iter()
            .map(|r| r["status"].clone())
            .collect::<Vec<_>>(),
        ["Completed", "Completed", "Paused", "Cancelled"]
    );
    let calls = mock.calls.lock().unwrap();
    assert_eq!(calls.iter().filter(|c| c.starts_with("DELETE ")).count(), 2);
}

#[tokio::test]
async fn token_rejected_during_delete_keeps_item_pending_and_manual_stop_blocks_renewal() {
    let (app, mock) = mock().await;
    add(&app, 1);
    enqueue(&app);
    mock.mode.store(191, Ordering::SeqCst);
    queue::run(&app).await.unwrap();
    assert_eq!(queue_row(&app)["status"], "WaitingToken");
    let item = one(&app.db(), "SELECT status,attempts FROM deletion_items", []).unwrap();
    assert_eq!(item, json!({"status":"Pending","attempts":0}));
    queue::control(&mut app.db(), &json!({"queue":1,"action":"stop"})).unwrap();
    let result = app
        .connect(json!({"kind":"page","page":"42","token":"renewed-fake"}))
        .await
        .unwrap();
    assert_eq!(result["resumed_queues"], 0);
    assert_eq!(queue_row(&app)["status"], "Paused");
}
async fn mock() -> (App, Mock) {
    let m = Mock::default();
    let mut app = fixture();
    let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    app.graph = MetaGraphClient::mock(format!("http://{}", server.local_addr().unwrap()));
    let router = Router::new().fallback(any(handler)).with_state(m.clone());
    tokio::spawn(async move { axum::serve(server, router).await.unwrap() });
    (app, m)
}
#[tokio::test]
async fn integration_auth_and_scan() {
    let (app, m) = mock().await;
    let arg = json!({"kind":"page","page":"42","token":"private-fake","save":false});
    for code in [190, 200] {
        m.mode.store(code, Ordering::SeqCst);
        let e = app.connect(arg.clone()).await.unwrap_err();
        assert!(!e.to_string().contains("private-fake"));
    }
    m.mode.store(0, Ordering::SeqCst);
    let mut wrong_page = arg.clone();
    wrong_page["page"] = json!("43");
    assert!(app.connect(wrong_page).await.is_err());
    let connected = app.connect(arg).await.unwrap();
    assert_eq!(connected["page"], "page:42:42");
    assert_eq!(connected["pages"], 1);
    assert!(!connected.to_string().contains("private-fake"));
    app.verify(connected["page"].as_str().unwrap())
        .await
        .unwrap();
    scanner::run(&app, 1).await.unwrap();
    let v = session(&app);
    assert_eq!(v["found"], 2);
    assert_eq!(v["duplicates"], 1);
    assert_eq!(v["pages_read"], 2);
    assert_eq!(v["status"], "Completed");
    assert!(!db::dashboard(&app)
        .unwrap()
        .to_string()
        .contains("private-fake"));
}

#[tokio::test]
async fn page_token_replacement_checks_identity_and_read_access_before_saving() {
    let (app, m) = mock().await;
    let arg = json!({"kind":"page","page":"42","replace":"page:42","token":"renewed-fake"});
    m.mode.store(100, Ordering::SeqCst);
    let identity = app.connect(arg.clone()).await.unwrap_err().to_string();
    assert!(identity.contains("HTTP 400, Meta 100/0"));
    assert!(!identity.contains("private-fake"));
    m.mode.store(201, Ordering::SeqCst);
    let permissions = app.connect(arg.clone()).await.unwrap_err().to_string();
    assert!(permissions.contains("HTTP 403, Meta 200/33"));
    assert!(!permissions.contains("private-fake"));
    let page = "page:42:42";
    assert_eq!(accounts::page_key(&app, page).unwrap(), "key");
    m.mode.store(0, Ordering::SeqCst);
    app.connect(arg).await.unwrap();
    assert_ne!(accounts::page_key(&app, page).unwrap(), "key");
    assert_eq!(
        *m.calls.lock().unwrap(),
        [
            "GET /me",
            "GET /me",
            "GET /42/published_posts",
            "GET /me",
            "GET /42/published_posts"
        ]
    );
}
#[tokio::test]
async fn integration_delete_only_confirmed_post_once() {
    let (app, m) = mock().await;
    add(&app, 1);
    enqueue(&app);
    queue::run(&app).await.unwrap();
    queue::run(&app).await.unwrap();
    assert_eq!(queue_row(&app)["success"], 1);
    assert_eq!(*m.calls.lock().unwrap(), ["GET /42_1", "DELETE /42_1"]);
}
#[tokio::test]
async fn timeout_review_then_explicit_retry() {
    let (app, m) = mock().await;
    add(&app, 1);
    enqueue(&app);
    m.mode.store(408, Ordering::SeqCst);
    queue::run(&app).await.unwrap();
    assert_eq!(queue_row(&app)["review"], 1);
    m.mode.store(0, Ordering::SeqCst);
    queue::control(&mut app.db(), &json!({"queue":1,"action":"retry"})).unwrap();
    queue::run(&app).await.unwrap();
    assert_eq!(queue_row(&app)["success"], 1);
    assert_eq!(
        *m.calls.lock().unwrap(),
        ["GET /42_1", "DELETE /42_1", "GET /42_1", "DELETE /42_1"]
    );
}
#[tokio::test]
async fn rate_pause_resume_and_offline() {
    let (app, m) = mock().await;
    add(&app, 1);
    enqueue(&app);
    m.mode.store(429, Ordering::SeqCst);
    let app = Arc::new(app);
    let worker = app.clone();
    let task = tokio::spawn(async move { queue::run(&worker).await.unwrap() });
    for _ in 0..100 {
        if queue_row(&app)["status"] == "WaitingRateLimit" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(queue_row(&app)["status"], "WaitingRateLimit");
    assert!(gate(&app.db()).unwrap() > now());
    queue::control(&mut app.db(), &json!({"queue":1,"action":"stop"})).unwrap();
    app.wake.notify_one();
    task.await.unwrap();
    assert_eq!(queue_row(&app)["status"], "Paused");
    let mut offline = fixture();
    offline.graph = MetaGraphClient::mock("http://127.0.0.1:1".into());
    assert_eq!(
        offline.request("fake", "me", &[], false).await,
        Err(Fault::Network)
    );
}
#[test]
fn performance() {
    for count in [10000, 100000] {
        let app = fixture();
        let t = Instant::now();
        let mut db = app.db();
        db.execute("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<?) INSERT INTO scan_items(scan,post,title,reason,video,reel,live,published,description) SELECT 1,'42_'||n,'Video '||n,'',n,'','',n,'' FROM seq",[count]).unwrap();
        db.execute(
            "UPDATE scan_sessions SET status='Completed',found=?1,eligible=?1",
            [count],
        )
        .unwrap();
        let write = t.elapsed();
        let t = Instant::now();
        let page = filter().list(&db, "list").unwrap();
        let read = t.elapsed();
        assert_eq!(page["items"].as_array().unwrap().len(), 250);
        let t = Instant::now();
        let v = plan::prepare(&mut db, filter()).unwrap();
        assert_eq!(v["total"], count);
        println!(
            "PERF {count}: insert {write:?}, query {read:?}, plan {:?}",
            t.elapsed()
        );
    }
}
#[test]
fn queue_reorder_cancel_draft_and_stale_credentials() {
    let app = fixture();
    add(&app, 100);
    let p = prepare(&app);
    let mut db = app.db();
    db.execute("DELETE FROM deletion_jobs WHERE confirmed IS NULL", [])
        .unwrap();
    assert!(plan::confirm(&mut db, &p).is_err());
    drop(db);
    let p = prepare(&app);
    app.db()
        .execute("UPDATE accounts SET revision='another'", [])
        .unwrap();
    assert!(plan::confirm(&mut app.db(), &p).is_err());
    enqueue(&app);
    let mut db = app.db();
    queue::control(&mut db, &json!({"queue":2,"action":"up"})).unwrap();
    assert_eq!(
        one(&db, "SELECT id FROM queues WHERE position=1", []).unwrap()["id"],
        2
    );
}
#[test]
fn scan_keeps_only_the_selected_dates_by_default() {
    let app = fixture();
    let mut inside = post(1);
    inside["created_time"] = json!("2026-12-18T16:59:59Z");
    let mut outside = post(2);
    outside["created_time"] = json!("2026-12-18T17:00:00Z");
    for keep in [false, true] {
        let id = scanner::start(
            &app,
            &json!({"page":"page:42:42","scope":"range",
            "start":"2026-12-18","end":"2026-12-18","includeOutside":keep}),
        )
        .unwrap();
        let mut db = app.db();
        let scan = one(&db, "SELECT * FROM scans WHERE id=?", [id]).unwrap();
        scanner::store_page(&mut db, &scan, &json!({"data":[inside,outside]})).unwrap();
        let scan = one(&db, "SELECT found,outside FROM scans WHERE id=?", [id]).unwrap();
        assert_eq!(scan["found"], 1);
        assert_eq!(scan["outside"], i64::from(keep));
        let plan = plan::Filter {
            scan: id,
            outside: true,
            ..Default::default()
        };
        assert_eq!(
            plan.list(&db, "ids").unwrap(),
            if keep { json!(["42_2"]) } else { json!([]) }
        );
    }
}

#[test]
fn end_day_inclusive_outside_and_url_redaction() {
    let app = fixture();
    app.db()
        .execute(
            "UPDATE scan_sessions SET start='2026-12-18',end='2026-12-18'",
            [],
        )
        .unwrap();
    let mut p = post(2);
    p["created_time"] = json!("2026-12-18T16:59:59Z");
    p["full_picture"] = json!("https://a.fbcdn.net/v?access_token=private-fake");
    let mut out = post(3);
    out["created_time"] = json!("2026-12-18T17:00:00Z");
    let mut early = post(4);
    early["created_time"] = json!("2026-12-17T16:59:59Z");
    ingest(&app, json!({"data":[post(1),p,out,out,early]}));
    let dashboard = db::dashboard(&app).unwrap();
    assert_eq!(dashboard["scans"][0]["outside_saved"], 2);
    assert_eq!(dashboard["scans"][0]["before_start"], 1);
    let outside = plan::Filter {
        outside: true,
        ..filter()
    };
    let result = outside.list(&app.db(), "list").unwrap();
    assert_eq!(result["summary"]["total"], 2);
    assert_eq!(result["summary"]["eligible"], 2);
    let selected = plan::Filter {
        outside: true,
        selected: vec!["42_4".into()],
        ..filter()
    };
    let mut plan = plan::prepare(&mut app.db(), selected).unwrap();
    assert_eq!(plan["total"], 1);
    assert_eq!(plan["filters"]["outside"], true);
    assert_eq!(plan::detail(&app.db(), &plan).unwrap()[0]["post"], "42_4");
    plan = plan::prepare(&mut app.db(), outside).unwrap();
    assert_eq!(plan["total"], 2);
    assert_eq!(prepare(&app)["total"], 2);
    assert_eq!(session(&app)["duplicates"], 1);
    assert_eq!(session(&app)["outside"], 2);
    assert_eq!(session(&app)["found"], 2);
    assert!(!filter()
        .list(&app.db(), "list")
        .unwrap()
        .to_string()
        .contains("private-fake"));
}
#[tokio::test]
async fn failed_preflight_can_be_checked_without_writing() {
    let (app, m) = mock().await;
    add(&app, 3);
    enqueue(&app);
    m.mode.store(100, Ordering::SeqCst);
    queue::run(&app).await.unwrap();
    assert!(s(&queue_row(&app), "error").contains("100/0"));
    assert_eq!(queue_row(&app)["failed"], 1);
    m.mode.store(0, Ordering::SeqCst);
    let checked = queue::check_post(&app, &json!({"queue":1,"post":"42_1"}))
        .await
        .unwrap();
    assert_eq!(checked["matches"], true);
    assert_eq!(*m.calls.lock().unwrap(), ["GET /42_1", "GET /42_1"]);
    assert_eq!(queue_row(&app)["failed"], 1);
    app.db()
        .execute(
            "UPDATE deletion_items SET error=? WHERE status='Failed'",
            [Fault::Unsupported.message()],
        )
        .unwrap();
    queue::control(&mut app.db(), &json!({"queue":1,"action":"retry"})).unwrap();
    assert_eq!(queue_row(&app)["pending"], 3);
}
#[tokio::test]
async fn suspended_queue_never_deletes_changed_post() {
    let (app, m) = mock().await;
    let mut saved = post(1);
    saved["message"] = json!("Original caption");
    ingest(&app, json!({"data":[saved]}));
    enqueue(&app);
    queue::run(&app).await.unwrap();
    assert_eq!(queue_row(&app)["skipped"], 1);
    assert_eq!(*m.calls.lock().unwrap(), ["GET /42_1"]);
    let checked = queue::check_post(&app, &json!({"queue":1,"post":"42_1"}))
        .await
        .unwrap();
    assert_eq!(checked["matches"], false);
    assert!(s(&checked, "issue").starts_with("[DOTO-POST-CHANGED]"));
    assert!(s(&checked, "issue").contains("nội dung bài"));
    assert_eq!(*m.calls.lock().unwrap(), ["GET /42_1", "GET /42_1"]);
    ingest(&app, json!({"data":[post(2)]}));
    let mut unrelated = plan::prepare(
        &mut app.db(),
        plan::Filter {
            selected: vec!["42_2".into()],
            ..filter()
        },
    )
    .unwrap();
    unrelated["post"] = json!(true);
    plan::confirm(&mut app.db(), &unrelated).unwrap();
    let confirmed = json!({"queue":1,"post":"42_1","postConsent":true});
    assert!(queue::retry_changed(&mut app.db(), &json!({"queue":1,"post":"42_1"})).is_err());
    let queue = queue::retry_changed(&mut app.db(), &confirmed).unwrap();
    assert!(queue::retry_changed(&mut app.db(), &confirmed).is_err());
    queue::run_scoped(&app, Some(queue)).await.unwrap();
    assert_eq!(
        one(&app.db(), "SELECT success FROM queues WHERE id=?", [queue]).unwrap()["success"],
        1
    );
    assert_eq!(
        plan::detail(&app.db(), &unrelated).unwrap()[0]["status"],
        "Pending"
    );
    assert_eq!(
        *m.calls.lock().unwrap(),
        ["GET /42_1", "GET /42_1", "GET /42_1", "DELETE /42_1"]
    );
}

#[tokio::test]
async fn confirmed_outside_post_deletes_after_date_change_but_preserves_identity() {
    let (app, m) = mock().await;
    app.db()
        .execute(
            "UPDATE scan_sessions SET start='2026-12-20',end='2026-12-22'",
            [],
        )
        .unwrap();
    let mut saved = post(1);
    saved["created_time"] = json!("2026-12-19T07:00:00Z");
    ingest(&app, json!({"data":[saved,post(2)]}));
    let outside = plan::Filter {
        outside: true,
        ..filter()
    };
    let mut plan = plan::prepare(&mut app.db(), outside).unwrap();
    plan["post"] = json!(true);
    plan["acceptChanged"] = json!(true);
    plan::confirm(&mut app.db(), &plan).unwrap();
    queue::run(&app).await.unwrap();
    assert_eq!(queue_row(&app)["success"], 1);
    assert_eq!(queue_row(&app)["skipped"], 1);
    assert_eq!(
        *m.calls.lock().unwrap(),
        ["GET /42_1", "DELETE /42_1", "GET /42_2"]
    );
    let items = plan::detail(&app.db(), &plan).unwrap();
    assert!(s(&items[1], "error").starts_with("[DOTO-POST-ID]"));
}

#[tokio::test]
async fn consenting_to_metadata_changes_does_not_allow_a_different_owner() {
    let (app, m) = mock().await;
    add(&app, 1);
    let mut plan = prepare(&app);
    plan["acceptChanged"] = json!(true);
    plan::confirm(&mut app.db(), &plan).unwrap();
    m.mode.store(77, Ordering::SeqCst);
    queue::run(&app).await.unwrap();
    assert_eq!(*m.calls.lock().unwrap(), ["GET /42_1"]);
    let item = &plan::detail(&app.db(), &plan).unwrap()[0];
    assert!(s(item, "error").starts_with("[DOTO-POST-OWNER]"));
}

#[tokio::test]
async fn admin_loss_after_preflight_leaves_confirmed_item_pending_and_blocks_delete() {
    let (mut app, m) = mock().await;
    add(&app, 1);
    enqueue(&app);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let access = access::Access::with_endpoint(&app.db(), endpoint).unwrap();
    let heartbeats = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = heartbeats.clone();
    let router = Router::new()
        .route(
            "/v1/login",
            axum::routing::post(|| async { Json(json!({"token":"x".repeat(43)})) }),
        )
        .route(
            "/v1/heartbeat",
            axum::routing::post(move || {
                let count = count.clone();
                async move {
                    if count.fetch_add(1, Ordering::SeqCst) == 0 {
                        StatusCode::NO_CONTENT
                    } else {
                        StatusCode::SERVICE_UNAVAILABLE
                    }
                }
            }),
        );
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    access.login("fixture", "test-only-password").await.unwrap();
    app.access = Some(access);
    let app = Arc::new(app);
    app.spawn(None).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if app.access.as_ref().unwrap().summary()["status"] == "offline"
                && queue_row(&app)["pending"] == 1
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    queue::control(&mut app.db(), &json!({"queue":1,"action":"pause"})).unwrap();
    app.wake.notify_one();
    assert_eq!(*m.calls.lock().unwrap(), ["GET /42_1"]);
    let item = one(&app.db(), "SELECT status,attempts FROM deletion_items", []).unwrap();
    assert_eq!(item["status"], "Pending");
    assert_eq!(item["attempts"], 0);
}
#[tokio::test]
async fn wait_for_token_and_permission_denied() {
    for mode in [190, 200] {
        let (app, m) = mock().await;
        add(&app, 1);
        enqueue(&app);
        m.mode.store(mode, Ordering::SeqCst);
        queue::run(&app).await.unwrap();
        let q = queue_row(&app);
        assert_eq!(
            q["status"],
            if mode == 190 {
                "WaitingToken"
            } else {
                "Failed"
            }
        );
        assert_eq!(q["success"], 0);
        assert_eq!(*m.calls.lock().unwrap(), ["GET /42_1"]);
    }
}
