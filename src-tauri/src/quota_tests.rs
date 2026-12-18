use crate::tests::{add, enqueue, fixture, post, queue_row};
use crate::*;
use axum::{
    extract::{Request, State},
    response::{IntoResponse, Response},
    routing::any,
    Json, Router,
};
use quota::{blocked, record, status, Metric};
use reqwest::header::HeaderMap;
use std::cell::Cell;
const AT: i64 = 1_800_000_000;
const PAGE: &str = "page:42:42";
fn key() -> ContextKey {
    ContextKey::new(PAGE, "post")
}
fn header(k: &'static str, raw: &str) -> Usage {
    let mut h = HeaderMap::new();
    h.insert(k, raw.parse().unwrap());
    Usage::at(&h, AT)
}
fn usage(n: i64) -> Usage {
    header(
        "X-APP-USAGE",
        &json!({"call_count":n,"total_cputime":3.min(n),"total_time":n}).to_string(),
    )
}
fn metric(n: i64) -> Metric {
    Metric {
        usage: usage(n),
        status: 200,
        subrequests: 1,
        ..Default::default()
    }
}
fn write(app: &App, k: &ContextKey, m: &Metric, t: i64) {
    record(&mut app.db(), k, "test", m, t).unwrap();
}
fn observe(app: &App, t: i64) -> quota::Status {
    status(&app.db(), &key(), t).unwrap()
}
macro_rules! thresholds {($(($name:ident,$pct:expr,$level:expr,$delay:expr,$cap:expr,$rest:expr)),*)=>{$(
 #[test] fn $name(){let app=fixture();write(&app,&key(),&metric($pct),AT);let s=observe(&app,AT);
 assert_eq!(s.peak,Some($pct));let p=s.policy;
 assert_eq!((p.level,p.delay,p.cap,p.rest),($level,$delay,$cap,$rest));assert_eq!(s.block.active(),$level==4);
 }
 )*}}
thresholds!(
    (zero, 0, 0, 3, 49, 60),
    (below_slow, 49, 0, 3, 49, 60),
    (slow, 50, 1, 5, 30, 120),
    (sixty_nine, 69, 1, 5, 30, 120),
    (warning, 70, 2, 10, 15, 300),
    (seventy_nine, 79, 2, 10, 15, 300),
    (restricted, 80, 3, 20, 5, 600),
    (eighty_four, 84, 3, 20, 5, 600),
    (pause, 85, 4, 20, 0, 600),
    (ninety_five, 95, 4, 20, 0, 600),
    (hundred, 100, 4, 20, 0, 600)
);
#[test]
fn absent_is_not_zero() {
    let app = fixture();
    write(&app, &key(), &Metric::default(), AT);
    let s = observe(&app, AT);
    assert!(s.peak.is_none());
    assert_eq!(
        (s.state, s.policy.delay, s.policy.cap, s.policy.rest),
        ("UNKNOWN", 10, 10, 180)
    );
}
#[test]
fn malformed_is_not_quota() {
    for raw in [
        "{",
        "null",
        "[]",
        r#"{"call_count":-1}"#,
        r#"{"total_time":"N/A"}"#,
    ] {
        assert_eq!(header("x-app-usage", raw).peak, None)
    }
}
#[test]
fn partial_header_protects_but_does_not_unlock() {
    let app = fixture();
    write(&app, &key(), &metric(92), AT);
    let u = header("x-app-usage", r#"{"total_cputime":72}"#);
    assert_eq!(u.peak, Some(72));
    write(
        &app,
        &key(),
        &Metric {
            usage: u,
            recovery: true,
            ..Default::default()
        },
        AT + 301,
    );
    assert!(observe(&app, AT + 301).block.active());
}
#[test]
fn business_scopes_and_regain_minutes() {
    let u = header(
        "x-business-use-case-usage",
        r#"{"123":[{"type":"pages","call_count":45,"total_cputime":72,"total_time":30,"estimated_time_to_regain_access":19},{"type":"ads_management","total_time":100,"estimated_time_to_regain_access":80}],"456":[{"type":"pages","total_time":55}]}"#,
    );
    assert_eq!(u.peak, Some(72));
    assert_eq!(u.wait, 1140);
    assert_eq!(u.samples.len(), 3);
    let app = fixture();
    write(
        &app,
        &key(),
        &Metric {
            usage: u,
            ..Default::default()
        },
        AT,
    );
    let b = observe(&app, AT).block;
    assert!(b.until > AT + 1140);
    assert_eq!(b.scopes, ["buc:123:pages"]);
    assert!(
        !blocked(&app.db(), &ContextKey::new("page:123:123", "post"))
            .unwrap()
            .active()
    );
}
#[test]
fn app_limit_shared_across_jobs() {
    let app = fixture();
    let mut a = key();
    a.job = 5;
    a.queue = 9;
    write(&app, &a, &metric(88), AT);
    let mut b = ContextKey::new("user:700:906", "published_posts");
    b.job = 99;
    b.queue = 20;
    assert!(blocked(&app.db(), &b).unwrap().active());
}
#[test]
fn page_switch_isolated() {
    let app = fixture();
    write(
        &app,
        &key(),
        &Metric {
            usage: header("x-page-usage", r#"{"call_count":94}"#),
            ..Default::default()
        },
        AT,
    );
    assert!(!blocked(&app.db(), &ContextKey::new("page:8:8", "post"))
        .unwrap()
        .active());
    assert!(
        blocked(&app.db(), &ContextKey::new("user:11:42", "published_posts"))
            .unwrap()
            .active()
    )
}
#[test]
fn user_and_endpoint_interlocks() {
    for code in [17, 613] {
        let app = fixture();
        let a = ContextKey::new("user:11:42", "post");
        write(
            &app,
            &a,
            &Metric {
                code,
                fault: Some(Fault::Rate),
                ..Default::default()
            },
            AT,
        );
        assert_eq!(
            blocked(&app.db(), &ContextKey::new("user:11:99", "published_posts"))
                .unwrap()
                .active(),
            code == 17
        );
        assert_eq!(
            blocked(&app.db(), &ContextKey::new("user:100:99", "post"))
                .unwrap()
                .active(),
            code == 613
        );
    }
}
#[test]
fn retry_after_http_date_and_seconds() {
    let date = httpdate::fmt_http_date(
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(AT as u64 + 1720),
    );
    assert_eq!(header("Retry-After", &date).retry, 1720);
    assert_eq!(header("retry-after", "401").retry, 401);
    assert_eq!(graph::classify(429, &json!({}), false), Err(Fault::Rate))
}
#[test]
fn graph_errors_and_subcodes() {
    for code in [4, 17, 32, 613, 80001, 80003, 80009, 80014] {
        let v = json!({"error":{"code":code,"error_subcode":2446079}});
        let mut m = Metric::default();
        m.body(&v);
        assert_eq!((m.code, m.subcode), (code, 2446079));
        assert_eq!(graph::classify(400, &v, true), Err(Fault::Rate))
    }
}
#[test]
fn cooldown_survives_disk_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("quota.db");
    let t = now();
    {
        let mut db = Connection::open(&path).unwrap();
        db::migrate(&mut db).unwrap();
        record(&mut db, &key(), "one", &metric(95), t).unwrap();
    }
    let mut db = Connection::open(&path).unwrap();
    db::migrate(&mut db).unwrap();
    assert!(blocked(&db, &key()).unwrap().until >= t + 300);
    assert_eq!(status(&db, &key(), t).unwrap().peak, Some(95));
}
#[test]
fn expired_while_waiting() {
    let app = fixture();
    write(&app, &key(), &metric(95), AT);
    write(
        &app,
        &key(),
        &Metric {
            fault: Some(Fault::Token),
            recovery: true,
            ..Default::default()
        },
        AT + 305,
    );
    let s = observe(&app, AT + 305);
    assert_eq!(s.state, "TOKEN_EXPIRED");
    assert!(s.block.review);
}
#[test]
fn recovery_hysteresis() {
    let app = fixture();
    write(&app, &key(), &metric(85), AT);
    for v in [75, 71] {
        let t = observe(&app, AT).block.until;
        let mut m = metric(v);
        m.recovery = true;
        write(&app, &key(), &m, t);
        let s = observe(&app, t);
        assert_eq!(s.block.active(), v == 75);
        assert_eq!(s.policy.cap, if v == 75 { 0 } else { 5 })
    }
}
#[test]
fn retry_maximum_and_backoff() {
    for (a, b) in [300, 600, 1200, 2400, 3600].iter().enumerate() {
        assert_eq!(
            rate::recovery_delay(a as i64, &Config::default(), 0, 3),
            b + 3
        );
    }
    let app = fixture();
    write(&app, &key(), &metric(99), AT);
    for _ in 0..5 {
        let t = observe(&app, AT).block.until;
        write(
            &app,
            &key(),
            &Metric {
                recovery: true,
                ..Default::default()
            },
            t,
        );
    }
    assert!(observe(&app, AT).block.review)
}
#[test]
fn missing_header_never_resets_cooldown() {
    let app = fixture();
    write(&app, &key(), &metric(88), AT);
    let b = observe(&app, AT).block;
    write(&app, &key(), &Metric::default(), AT + 1);
    let s = observe(&app, AT + 1);
    assert_eq!(s.block.until, b.until);
    assert_eq!(s.peak, Some(88));
    assert!(s.missing)
}
#[test]
fn stale_has_no_active_quota() {
    let app = fixture();
    write(&app, &key(), &metric(78), AT);
    let s = observe(&app, AT + 121);
    assert_eq!(s.state, "STALE");
    assert_eq!(s.peak, None);
    assert_eq!(s.policy.cap, 10);
}
#[test]
fn queue_sizes_are_independent() {
    let c = Config::default();
    let p = c.policy(c.level(Some(75)), 0);
    assert_eq!(
        plan::split(200, c.size().unwrap() as usize),
        [49, 49, 49, 49, 4]
    );
    assert_eq!(plan::split(49, p.cap as usize), [15, 15, 15, 4]);
}
#[test]
fn nested_throttle() {
    let mut m = Metric::default();
    m.body(&json!([{"code":200,"body":"true"},{"code":400,"body":"{\"error\":{\"code\":80001}}"}]));
    assert_eq!(m.fault, Some(Fault::Rate));
    assert_eq!(m.subrequests, 2)
}
#[test]
fn retention_rollup_does_not_drop_gate() {
    let app = fixture();
    write(&app, &key(), &metric(99), AT);
    quota::maintain(&app.db(), AT + 100 * 86400).unwrap();
    assert_eq!(
        one(&app.db(), "SELECT http FROM api_daily", []).unwrap()["http"],
        1
    );
    assert!(blocked(&app.db(), &key()).unwrap().active());
}
#[test]
fn input_validation_and_forced_conservative() {
    let mut c = Config {
        mode: "conservative".into(),
        ..Default::default()
    };
    assert_eq!(c.policy(0, 0).cap, 10);
    c.thresholds = [5, 6, 7, 8];
    assert!(c.size().is_err());
    c.resume = 3;
    c.tiers[2][1] = 0;
    assert!(c.size().is_err())
}
#[test]
fn old_install_upgrade() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../migrations/001.sql"))
        .unwrap();
    db.execute(
        "INSERT INTO settings VALUES(1,?)",
        [r#"{"thresholds":[50,70,85,95],"theme":"dark","limit":49}"#],
    )
    .unwrap();
    db.execute("INSERT INTO api_usage(wait) VALUES(1000)", [])
        .unwrap();
    db::migrate(&mut db).unwrap();
    let c = config(&db).unwrap();
    assert_eq!(c.thresholds, [50, 70, 80, 85]);
    assert_eq!(c.limit, 49);
    assert_eq!(c.theme, "dark");
    assert!(blocked(&db, &key()).unwrap().active())
}
#[derive(Clone, Default)]
struct FakeMeta {
    calls: Arc<Mutex<Vec<String>>>,
    throttle: bool,
}
async fn meta(State(m): State<FakeMeta>, req: Request) -> Response {
    let path = req.uri().path();
    let write = req.method() == "DELETE";
    let mut calls = m.calls.lock().unwrap();
    calls.push(format!("{} {path}", req.method()));
    let count = calls.iter().filter(|v| v.starts_with("DELETE")).count();
    if m.throttle {
        return (
            reqwest::StatusCode::TOO_MANY_REQUESTS,
            [("retry-after", "1600")],
            Json(json!({"error":{"code":4,"error_subcode":201}})),
        )
            .into_response();
    }
    let body = if write {
        json!({"success":true})
    } else if path == "/me" {
        json!({"id":"42"})
    } else if path == "/" {
        let mut v = json!({});
        for i in 1..=49 {
            v[format!("42_{i}")] = post(i)
        }
        v
    } else {
        post(path.rsplit('_').next().unwrap().parse().unwrap())
    };
    let peak = if count == 8 && write {
        86
    } else if count >= 8 {
        40
    } else {
        75
    };
    (
        [(
            "x-app-usage",
            json!({"call_count":peak,"total_cputime":2,"total_time":3}).to_string(),
        )],
        Json(body),
    )
        .into_response()
}
async fn server(throttle: bool) -> (App, FakeMeta) {
    let mut app = fixture();
    let state = FakeMeta {
        throttle,
        ..Default::default()
    };
    let sock = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    app.graph = MetaGraphClient::mock(format!("http://{}", sock.local_addr().unwrap()));
    let router = Router::new().fallback(any(meta)).with_state(state.clone());
    tokio::spawn(async move { axum::serve(sock, router).await.unwrap() });
    (app, state)
}
#[tokio::test]
async fn shared_lock_blocks_second_worker_and_delete() {
    let (app, m) = server(true).await;
    let a = key();
    let b = ContextKey::new("page:902:902", "post");
    let (x, y) = tokio::join!(
        app.send(&a, "private-fake", "me", &[], false),
        app.send(&b, "second", "me", &[], false)
    );
    assert_eq!(x, Err(Fault::Rate));
    assert_eq!(y, Err(Fault::Rate));
    assert_eq!(
        app.send(&a, "private-fake", "42_1", &[], true).await,
        Err(Fault::Rate)
    );
    assert_eq!(m.calls.lock().unwrap().len(), 1);
    let r = one(&app.db(), "SELECT * FROM api_request_metrics", []).unwrap();
    assert_eq!(r["retry_after"], 1600);
    assert_eq!(r["subcode"], 201);
    assert!(!r.to_string().contains("private-fake"));
    assert!(observe(&app, now()).block.until >= n(&r, "created") + 1600)
}
#[tokio::test]
async fn cache_and_manual_debounce() {
    let (app, m) = server(false).await;
    for force in [false, false, true, true] {
        app.check_limit(PAGE, force).await.unwrap();
    }
    assert_eq!(m.calls.lock().unwrap().len(), 1);
    let r = insights::dashboard(&app, &json!({"page":PAGE})).unwrap();
    assert_eq!(r["stats"]["http"], 1);
    assert!(r["estimate"]["range"].is_null());
}
#[tokio::test]
async fn spike_during_group_preserves_snapshot_and_resumes() {
    TEST_TIME
        .scope(Cell::new(AT), async {
            let (app, m) = server(false).await;
            add(&app, 49);
            enqueue(&app);
            write(&app, &key(), &metric(75), AT);
            queue::run(&app).await.unwrap();
            let q = queue_row(&app);
            assert_eq!(q["success"], 49);
            assert_eq!(q["total"], 49);
            let calls = m.calls.lock().unwrap();
            // The group can shrink after a read. Re-check after the rest period.
            let checked = calls
                .iter()
                .filter(|p| p.starts_with("GET /42_"))
                .collect::<std::collections::HashSet<_>>();
            assert_eq!(checked.len(), 49);
            assert!(!calls.iter().any(|p| p == "GET /"));
            for (i, call) in calls
                .iter()
                .enumerate()
                .filter(|(_, c)| c.starts_with("DELETE "))
            {
                assert_eq!(calls[i - 1], call.replacen("DELETE ", "GET ", 1));
            }
            let probe = calls.iter().position(|s| s == "GET /me").unwrap();
            assert_eq!(
                calls[..probe]
                    .iter()
                    .filter(|s| s.starts_with("DELETE"))
                    .count(),
                8
            );
            assert_eq!(
                calls[probe..]
                    .iter()
                    .filter(|s| s.starts_with("DELETE"))
                    .count(),
                41
            );
            let ids = calls
                .iter()
                .filter(|s| s.starts_with("DELETE"))
                .collect::<std::collections::HashSet<_>>();
            assert_eq!(ids.len(), 49);
            let events = rows(&app.db(), "SELECT event FROM api_rate_limit_events", []).unwrap();
            assert!(events.iter().any(|r| r["event"] == "Recovered"));
            assert!(now() >= AT + 300)
        })
        .await
}
#[tokio::test]
async fn manual_pause_stays_paused() {
    let (app, m) = server(false).await;
    add(&app, 1);
    enqueue(&app);
    let t = now();
    write(&app, &key(), &metric(90), t);
    queue::control(&mut app.db(), &json!({"queue":1,"action":"pause"})).unwrap();
    assert!(queue::control(&mut app.db(), &json!({"queue":1,"action":"resume"})).is_err());
    let mut good = metric(3);
    good.recovery = true;
    write(&app, &key(), &good, t + 301);
    queue::run(&app).await.unwrap();
    assert_eq!(queue_row(&app)["status"], "Paused");
    assert!(m.calls.lock().unwrap().is_empty());
}
#[test]
fn stricter_policy_latches_but_weaker_never_bypasses() {
    let app = fixture();
    write(&app, &key(), &metric(80), AT);
    let c = Config {
        thresholds: [30, 50, 70, 79],
        resume: 65,
        ..Default::default()
    };
    quota::apply_threshold(&app.db(), &c, AT).unwrap();
    let due = observe(&app, AT).block.until;
    assert!(due > AT);
    quota::apply_threshold(&app.db(), &Config::default(), AT + 1).unwrap();
    assert_eq!(observe(&app, AT + 1).block.until, due)
}
#[test]
fn unknown_app_metrics_and_dashboard_have_no_invented_quota() {
    let app = fixture();
    let v = insights::dashboard(&app, &json!({"page":PAGE,"total":49})).unwrap();
    assert_eq!(v["status"]["state"], "UNKNOWN");
    assert!(v["status"]["peak"].is_null());
    assert!(v["estimate"].is_null());
    // 49 items create 48 gaps. Four group breaks replace the 10s gap.
    assert_eq!(v["eta"], 44 * 10 + 4 * 180);
    assert_eq!(v["stats"]["http"], 0);
}
#[test]
fn forecast_needs_comparable_history() {
    let app = fixture();
    let t = now();
    for i in 0..22 {
        let mut m = metric(30 + i);
        m.write = true;
        write(&app, &key(), &m, t - 30 + i);
    }
    let v = insights::dashboard(&app, &json!({"page":PAGE,"window":300})).unwrap();
    assert!(v["estimate"]["range"]["high"].is_number());
    assert_eq!(v["stats"]["writes"], 22);
    assert!(!v["series"].as_array().unwrap().is_empty());
}
#[test]
fn multiple_pages_can_share_a_business_object() {
    let app = fixture();
    let b = ContextKey::new("page:8:8", "post");
    for (k, x) in [(&b, 40), (&key(), 89)] {
        let usage = header(
            "X-Business-Use-Case-Usage",
            &json!({"99":[{"type":"pages","call_count":x}]}).to_string(),
        );
        write(
            &app,
            k,
            &Metric {
                usage,
                ..Default::default()
            },
            AT,
        )
    }
    assert!(blocked(&app.db(), &b).unwrap().active());
}
#[test]
fn group_boundaries_do_not_repartition_logical_queue() {
    let c = Config::default();
    let p = c.policy(c.level(Some(75)), 0);
    let groups = plan::split(49, p.cap as usize);
    assert_eq!(groups, vec![15, 15, 15, 4]);
    let app = fixture();
    add(&app, 200);
    enqueue(&app);
    write(&app, &key(), &metric(75), now());
    let q = rows(&app.db(), "SELECT total FROM queues ORDER BY position", []).unwrap();
    assert_eq!(
        q.iter().map(|v| n(v, "total")).collect::<Vec<_>>(),
        [49, 49, 49, 49, 4]
    );
    let r = db::dashboard(&app).unwrap();
    assert_eq!(r["queues"][0]["page_ref"], PAGE);
}
#[tokio::test]
async fn mandatory_wait_beats_custom_settings_and_manual_probe() {
    let (app, server) = server(false).await;
    let mut m = metric(25);
    m.usage.retry = 1800;
    m.usage.wait = 1800;
    write(&app, &key(), &m, now());
    let c = Config {
        mode: "custom".into(),
        cooldown: 30,
        ..Default::default()
    };
    quota::apply_threshold(&app.db(), &c, now()).unwrap();
    assert!(app.check_limit(PAGE, true).await.is_err());
    assert!(server.calls.lock().unwrap().is_empty());
}
#[test]
fn usage_export_is_redacted() {
    let app = fixture();
    write(&app, &key(), &metric(87), now());
    let dir = tempfile::tempdir().unwrap();
    for kind in ["usage", "events"] {
        let r = report::export(
            &app.db(),
            dir.path(),
            &json!({"report":kind,"format":"json"}),
        )
        .unwrap();
        let text = std::fs::read_to_string(s(&r, "path")).unwrap();
        assert!(!text.contains("private-fake"));
        assert!(!text.contains("access_token"));
        assert!(!text.contains("https://"));
        assert!(n(&r, "count") > 0)
    }
}
