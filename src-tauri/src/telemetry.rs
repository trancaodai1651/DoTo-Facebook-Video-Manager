use crate::*;

pub fn record(db: &Connection, source: &str, message: &str, queue: i64) -> Result<()> {
    let (code, http, meta, subcode) = diagnostic(message);
    db.execute(
        "INSERT INTO admin_events(at,source,code,http,meta,subcode,queue) SELECT
         unixepoch(),?1,?2,?3,?4,?5,?6 WHERE NOT EXISTS(SELECT 1 FROM admin_events
          WHERE at >= unixepoch()-10 AND source=?1 AND code=?2 AND http=?3 AND meta=?4 AND subcode=?5 AND queue=?6)",
        params![source, code, http, meta, subcode, queue],
    )?;
    db.execute("DELETE FROM admin_events WHERE id <= (SELECT max(id)-1000 FROM admin_events) OR at<unixepoch()-2592000", [])?;
    Ok(())
}

fn diagnostic(message: &str) -> (&str, u16, u32, u32) {
    let code = message
        .strip_prefix('[')
        .and_then(|value| value.split_once(']'))
        .map(|(code, _)| code)
        .filter(|code| {
            code.starts_with("DOTO-")
                && code.len() <= 64
                && code
                    .bytes()
                    .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == b'-')
        })
        .unwrap_or("DOTO-OPERATION");
    let Some((_, suffix)) = message
        .strip_suffix(')')
        .and_then(|value| value.rsplit_once(" (HTTP "))
    else {
        return (code, 0, 0, 0);
    };
    let (http, codes) = suffix.split_once(", Meta ").unwrap_or((suffix, ""));
    let (meta, subcode) = codes.split_once('/').unwrap_or(("", ""));
    (
        code,
        http.parse().unwrap_or(0),
        meta.parse().unwrap_or(0),
        subcode.parse().unwrap_or(0),
    )
}

impl App {
    pub fn report_error(&self, source: &str, message: &str) {
        if self.access.is_some() {
            let _ = record(&self.db(), source, message, 0);
        }
    }

    pub async fn report_device(&self) -> Result<()> {
        let Some(access) = &self.access else {
            return Ok(());
        };
        if !access.active() {
            return Ok(());
        }
        let task = self.task.load(Ordering::SeqCst);
        let (event_id, report) = {
            let db = self.db();
            let queues = rows(&db,
                "WITH shortlist AS (SELECT q.id,q.status FROM deletion_queues q JOIN deletion_jobs j ON q.job=j.id
                  WHERE j.confirmed IS NOT NULL ORDER BY q.status NOT IN
                  ('Running','WaitingRateLimit','WaitingNetwork','WaitingToken','Pending','Paused','NeedsReview'),q.id DESC LIMIT 30)
                 SELECT q.id,q.status,count(*) total,sum(i.status='Success') success,sum(i.status='Failed') failed,
                   sum(i.status IN ('Skipped','Cancelled')) skipped,sum(i.status='NeedsReview') review,
                   sum(i.status IN ('Pending','Sending')) pending
                 FROM shortlist q JOIN deletion_items i ON i.queue=q.id GROUP BY q.id
                 ORDER BY q.status NOT IN ('Running','WaitingRateLimit','WaitingNetwork','WaitingToken','Pending','Paused','NeedsReview'),q.id DESC", [])?;
            let events = rows(&db,"SELECT id,at,source,code,http,meta,subcode,queue FROM admin_events ORDER BY id LIMIT 50",[])?;
            let event_id = events.last().map_or(0, |event| n(event, "id"));
            let state = if task == -1 {
                "queue"
            } else if task > 0 {
                "scan"
            } else {
                "idle"
            };
            (
                event_id,
                json!({"activity":state,"task":task.max(0),"queues":queues,"events":events}),
            )
        };
        if access.report(&report).await && event_id != 0 {
            self.db()
                .execute("DELETE FROM admin_events WHERE id<=?", [event_id])?;
        }
        Ok(())
    }
}

#[test]
fn outbound_diagnostic_uses_only_codes_and_integers() {
    assert_eq!(
        diagnostic("[DOTO-META-UNSUPPORTED] sensitive text (HTTP 400, Meta 100/33)"),
        ("DOTO-META-UNSUPPORTED", 400, 100, 33)
    );
    assert_eq!(
        diagnostic("arbitrary request data"),
        ("DOTO-OPERATION", 0, 0, 0)
    );
    assert_eq!(
        diagnostic("[DOTO-lower-case] message (HTTP 403)"),
        ("DOTO-OPERATION", 403, 0, 0)
    );
}

#[tokio::test]
async fn authenticated_snapshot_sends_activity_and_redacted_errors() {
    use axum::{http::StatusCode, routing::post, Json, Router};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/", listener.local_addr().unwrap())
        .parse()
        .unwrap();
    let (sent, got) = tokio::sync::oneshot::channel();
    let sent = Arc::new(Mutex::new(Some(sent)));
    let server = Router::new()
        .route(
            "/v1/login",
            post(|| async { Json(json!({"token":"x".repeat(43)})) }),
        )
        .route(
            "/v1/report",
            post(
                move |headers: axum::http::HeaderMap, Json(payload): Json<Value>| {
                    let sent = sent.clone();
                    async move {
                        assert_eq!(
                            headers["authorization"].to_str().unwrap(),
                            format!("Bearer {}", "x".repeat(43))
                        );
                        sent.lock().unwrap().take().unwrap().send(payload).unwrap();
                        StatusCode::NO_CONTENT
                    }
                },
            ),
        );
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let mut app = crate::tests::fixture();
    crate::tests::add(&app, 1);
    let access = access::Access::with_endpoint(&app.db(), endpoint).unwrap();
    access.login("fixture", "fixture-password").await.unwrap();
    app.access = Some(access);
    app.task.store(1, Ordering::SeqCst);
    app.report_error(
        "app",
        "[DOTO-META-UNSUPPORTED] private-fake (HTTP 400, Meta 100/33)",
    );
    app.report_device().await.unwrap();
    let payload = got.await.unwrap();
    assert_eq!(payload["activity"], "scan");
    assert_eq!(payload["events"][0]["meta"], 100);
    assert_eq!(payload["events"][0]["subcode"], 33);
    assert!(!payload.to_string().contains("private-fake"));
    assert!(rows(&app.db(), "SELECT id FROM admin_events", [])
        .unwrap()
        .is_empty());
}
