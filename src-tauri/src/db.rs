use crate::*;
use rusqlite::{types::ValueRef, Params};

pub fn rows(db: &Connection, sql: &str, args: impl Params) -> Result<Vec<Value>> {
    let mut stmt = db.prepare_cached(sql)?;
    let names: Vec<_> = stmt.column_names().iter().map(|x| x.to_string()).collect();
    let mut out = Vec::new();
    let mut rs = stmt.query(args)?;
    while let Some(row) = rs.next()? {
        let mut v = json!({});
        for (i, k) in names.iter().enumerate() {
            v[k] = match row.get_ref(i)? {
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                _ => Value::Null,
            };
        }
        out.push(v);
    }
    Ok(out)
}
pub fn one(db: &Connection, sql: &str, args: impl Params) -> Result<Value> {
    rows(db, sql, args)?
        .into_iter()
        .next()
        .context("Không tìm thấy dữ liệu")
}
pub fn audit(db: &Connection, event: &str, detail: impl ToString) -> Result<()> {
    db.execute(
        "INSERT INTO audit_logs(event,detail) VALUES(?,?)",
        params![event, detail.to_string()],
    )?;
    tracing::info!(event, "local event");
    Ok(())
}
pub fn migrate(db: &mut Connection) -> Result<()> {
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA busy_timeout=5000;")?;
    let tx = db.transaction()?;
    match tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? {
        0 => tx.execute_batch(include_str!("../migrations/001.sql"))?,
        1..=4 => (),
        _ => bail!("Cần phiên bản ứng dụng mới hơn"),
    }
    if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 1 {
        tx.execute_batch(include_str!("../migrations/002.sql"))?;
    }
    if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 2 {
        tx.execute_batch(include_str!("../migrations/003.sql"))?;
    }
    if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 3 {
        tx.execute_batch(include_str!("../migrations/004.sql"))?;
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS scan_outside AS SELECT * FROM scan_items WHERE 0;
        CREATE UNIQUE INDEX IF NOT EXISTS outside_post ON scan_outside(scan,post);
        CREATE INDEX IF NOT EXISTS outside_time ON scan_outside(scan,published);
        CREATE VIEW IF NOT EXISTS deletion_snapshots AS
            SELECT scan,post,title,kind,video,live,reel,signature,reason,0 outside FROM scan_items
            UNION ALL
            SELECT scan,post,title,kind,video,live,reel,signature,reason,1 outside FROM scan_outside;
        CREATE TABLE IF NOT EXISTS token_expiry(page TEXT PRIMARY KEY REFERENCES pages(ref),
            expires INTEGER, data_expires INTEGER, valid INTEGER NOT NULL, checked INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS skipped_updates(version TEXT PRIMARY KEY NOT NULL);
        CREATE TABLE IF NOT EXISTS installation(id INTEGER PRIMARY KEY CHECK(id=1),device TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS workspace_owner(username TEXT PRIMARY KEY NOT NULL);
        CREATE TABLE IF NOT EXISTS admin_events(id INTEGER PRIMARY KEY AUTOINCREMENT,at INTEGER NOT NULL,
            source TEXT NOT NULL,code TEXT NOT NULL,http INTEGER NOT NULL,meta INTEGER NOT NULL,
            subcode INTEGER NOT NULL,queue INTEGER NOT NULL);",
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO settings VALUES(1,?)",
        [serde_json::to_string(&Config::default())?],
    )?;
    tx.execute_batch("DELETE FROM deletion_jobs WHERE confirmed IS NULL;
 UPDATE scan_sessions SET status='Paused' WHERE status IN ('Running','WaitingNetwork','WaitingRateLimit');
 UPDATE deletion_items SET status='NeedsReview',error='[DOTO-DELETE-RECOVERY] Ứng dụng dừng khi gửi yêu cầu' WHERE status='Sending';
 UPDATE deletion_queues SET status='Paused' WHERE status IN ('Running','WaitingNetwork','WaitingRateLimit','Pending');
 UPDATE deletion_queues SET status='NeedsReview' WHERE EXISTS(SELECT 1 FROM deletion_items WHERE queue=deletion_queues.id AND status='NeedsReview');
 UPDATE deletion_queues SET status=CASE WHEN EXISTS(SELECT 1 FROM deletion_items WHERE queue=deletion_queues.id AND status IN ('Skipped','Failed')) THEN 'CompletedWithErrors' ELSE 'Completed' END,finished=unixepoch() WHERE status='Paused' AND NOT EXISTS(SELECT 1 FROM deletion_items WHERE queue=deletion_queues.id AND status IN ('Pending','Sending','NeedsReview'));
 UPDATE pages SET available=0 WHERE account IN (SELECT id FROM accounts WHERE saved=0);")?;
    tx.execute("UPDATE settings SET value=json_set(value,'$.resume',min(75,json_extract(value,'$.thresholds[3]')-1)) WHERE json_type(value,'$.resume') IS NULL",[])?;
    quota::maintain(&tx, now())?;
    tx.commit()?;
    Ok(())
}
pub fn dashboard(app: &App) -> Result<Value> {
    let db = app.db();
    Ok(json!({
    "accounts":rows(&db,"SELECT * FROM accounts ORDER BY checked DESC",[])?,
    "pages":rows(&db,"SELECT p.ref,p.name,p.id,p.account,p.available,a.name owner,
        t.expires,t.data_expires,t.valid token_valid,t.checked token_checked FROM pages p
        JOIN accounts a ON p.account=a.id LEFT JOIN token_expiry t ON t.page=p.ref ORDER BY p.name",[])?,
    "scans":rows(&db,&format!("{SCAN_INFO} ORDER BY id DESC LIMIT 100"),[])?,
    "queues":rows(&db,"SELECT q.*,s.page page_ref FROM queues q JOIN scan_sessions s ON q.scan=s.id WHERE q.confirmed IS NOT NULL ORDER BY CASE WHEN q.status IN ('Running','WaitingRateLimit','WaitingNetwork') THEN 0 WHEN pending>0 THEN 1 ELSE 2 END,job,position LIMIT 100",[])?,
    "summary":one(&db,"SELECT (SELECT count(distinct id) FROM pages WHERE available=1) pages,(SELECT coalesce(sum(found),0) FROM scans) found,count(*) total,coalesce(sum(status='Success'),0) success,coalesce(sum(status='Failed'),0) failed,coalesce(sum(status='NeedsReview'),0) review,coalesce(sum(status IN ('Pending','Sending')),0) pending,(SELECT count(*) FROM deletion_queues WHERE status='Running') active FROM deletion_items WHERE status!='Draft'",[])?,
    "usage":rows(&db,"SELECT created,peak FROM api_request_metrics ORDER BY id DESC LIMIT 1",[])?.first(),
    "config":config(&db)?,
    "busy":app.busy.load(Ordering::SeqCst)
    }))
}
pub const SCAN_INFO: &str = "SELECT id,page,name,page_id,start,end,created,finished,status,calls,pages_read,duplicates,outside,found,eligible,estimated,error,due,
    (SELECT count(*) FROM scan_outside WHERE scan=scans.id) outside_saved,
    (SELECT count(*) FROM scan_outside WHERE scan=scans.id AND published<unixepoch(scans.start,'-7 hours')) before_start
    FROM scans";
pub fn config(db: &Connection) -> Result<Config> {
    Ok(serde_json::from_str(&db.query_row(
        "SELECT value FROM settings",
        [],
        |r| r.get::<_, String>(0),
    )?)?)
}
