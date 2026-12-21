//! Scope resolution, durable interlocks and adaptive execution policy.
use crate::*;
use rate::{recovery_delay, Policy, APP, TTL};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Default)]
pub struct ContextKey {
    pub page: String,
    pub account: String,
    pub endpoint: &'static str,
    pub category: &'static str,
    pub job: i64,
    pub queue: i64,
    pub retry: bool,
    pub manual: bool,
    pub diagnostic: Option<graph::RequestDiagnostic>,
}
impl ContextKey {
    pub fn new(reference: &str, endpoint: &'static str) -> Self {
        let (account, page) = if reference.matches(':').count() == 2 {
            reference.rsplit_once(':').unwrap()
        } else {
            (reference, "")
        };
        Self {
            page: page.into(),
            account: account.into(),
            endpoint,
            category: "read",
            ..Default::default()
        }
    }
    pub fn queue(q: &Value) -> Self {
        let mut k = Self::new(s(q, "page"), "post");
        k.job = n(q, "job");
        k.queue = n(q, "id");
        k.category = "delete";
        k
    }
    pub fn user(&self) -> &str {
        self.account.strip_prefix("user:").unwrap_or("")
    }
    pub fn keys(&self, db: &Connection) -> Result<Vec<String>> {
        let mut keys = vec![
            APP.to_owned(),
            "unknown".into(),
            format!("endpoint:{}", self.endpoint),
        ];
        if !self.user().is_empty() {
            keys.push(self.account.clone())
        }
        if !self.page.is_empty() {
            keys.push(format!("page:{}", self.page));
            let mut stmt = db.prepare_cached("SELECT scope FROM api_scope_links WHERE page=?")?;
            for a in stmt.query_map([&self.page], |r| r.get(0))? {
                keys.push(a?)
            }
        }
        Ok(keys)
    }
    fn throttle_scope(&self, code: i64) -> String {
        match code {
            4 => APP.into(),
            17 if !self.user().is_empty() => self.account.clone(),
            32 | 80001 if !self.page.is_empty() => format!("page:{}", self.page),
            613 => format!("endpoint:{}", self.endpoint),
            _ => "unknown".into(),
        }
    }
}
#[derive(Default, Debug, Serialize, Clone)]
pub struct Block {
    pub until: i64,
    pub review: bool,
    pub throttled: bool,
    pub scopes: Vec<String>,
}
impl Block {
    pub fn active(&self) -> bool {
        !self.scopes.is_empty()
    }
}
pub fn blocked(db: &Connection, k: &ContextKey) -> Result<Block> {
    let mut b = Block::default();
    let keys = k.keys(db)?;
    for r in rows(db, "SELECT * FROM api_cooldowns", [])? {
        let key = s(&r, "scope");
        if keys.iter().any(|v| v == key) {
            b.scopes.push(key.into());
            b.until = b.until.max(n(&r, "until"));
            b.review |= r["review"] == 1;
            b.throttled |= r["reason"] == "THROTTLED";
        }
    }
    Ok(b)
}
#[derive(Serialize, Debug)]
pub struct Status {
    pub peak: Option<i64>,
    pub last: Option<i64>,
    pub state: &'static str,
    pub block: Block,
    pub policy: Policy,
    pub samples: Vec<Value>,
    pub age: Option<i64>,
    pub token: &'static str,
    pub connection: &'static str,
    pub ramp: i64,
    pub missing: bool,
}
pub fn status(db: &Connection, k: &ContextKey, at: i64) -> Result<Status> {
    let c = config(db)?;
    let block = blocked(db, k)?;
    let keys = json!(k.keys(db)?).to_string();
    let samples=rows(db,"SELECT scope,source,object_id,buc,calls,cpu,wall,minutes,peak,created FROM api_usage_snapshots WHERE id IN (SELECT max(id) FROM api_usage_snapshots WHERE scope IN (SELECT value FROM json_each(?)) AND relevant=1 AND peak IS NOT NULL GROUP BY scope)",[keys])?;
    let last = samples.iter().map(|r| n(r, "created")).max();
    let age = last.map(|ts| (at - ts).max(0));
    let peak = samples
        .iter()
        .filter(|r| at - n(r, "created") <= TTL)
        .filter_map(|r| r["peak"].as_i64())
        .max();
    let latest=rows(db,"SELECT created,error,status,success,peak FROM api_request_metrics WHERE page=? AND account=? AND category<>'token_expiry' ORDER BY id DESC LIMIT 1",params![k.page,k.account])?.pop().unwrap_or_default();
    let missing = latest.is_object() && latest["peak"].is_null();
    let ramp = db.query_row(
        "SELECT coalesce((SELECT level FROM api_schedule WHERE page=?),0)",
        [&k.page],
        |r| r.get::<_, i64>(0),
    )?;
    let token = match s(&latest, "error") {
        "WaitingToken" => "TOKEN_EXPIRED",
        "PermissionDenied" => "PERMISSION_DENIED",
        _ if latest["success"] == 1 => "VALID",
        _ => "UNKNOWN",
    };
    let connection = match latest["status"].as_i64() {
        Some(0) => "OFFLINE",
        Some(_) => "ONLINE",
        None => "UNKNOWN",
    };
    let state = if matches!(token, "TOKEN_EXPIRED" | "PERMISSION_DENIED") {
        token
    } else if block.review {
        "NeedsReview"
    } else if block.active() {
        if at >= block.until {
            "RECOVERING"
        } else if block.throttled {
            "THROTTLED"
        } else {
            "COOLDOWN"
        }
    } else if ramp > 0 {
        "RECOVERING"
    } else if peak.is_none() && last.is_some() {
        "STALE"
    } else if peak.is_none() || missing {
        "UNKNOWN"
    } else {
        "FRESH"
    };
    let level = c.level(peak);
    let mut policy = c.policy(if block.active() { 4 } else { level }, ramp);
    if missing && !block.active() {
        let safe = c.policy(-1, ramp);
        policy.cap = policy.cap.min(safe.cap);
        policy.delay = policy.delay.max(safe.delay);
        policy.rest = policy.rest.max(safe.rest);
    }
    Ok(Status {
        peak,
        last,
        state,
        block,
        policy,
        samples,
        age,
        token,
        connection,
        ramp,
        missing,
    })
}
#[derive(Default)]
pub struct Metric {
    pub status: i64,
    pub code: i64,
    pub subcode: i64,
    pub elapsed: i64,
    pub write: bool,
    pub fault: Option<Fault>,
    pub subrequests: i64,
    pub recovery: bool,
    pub usage: Usage,
}
impl Metric {
    pub fn body(&mut self, body: &Value) {
        self.code = n(&body["error"], "code");
        self.subcode = n(&body["error"], "error_subcode");
        // A non-batch client never treats an array as a successful write.
        if let Some(list) = body.as_array() {
            self.subrequests = list.len() as i64;
            for sub in list {
                let b = serde_json::from_str::<Value>(s(sub, "body")).unwrap_or_default();
                if graph::classify(n(sub, "code") as u16, &b, false) == Err(Fault::Rate) {
                    self.code = n(&b["error"], "code");
                    self.subcode = n(&b["error"], "error_subcode");
                    self.fault = Some(Fault::Rate);
                }
            }
        }
    }
}
fn event(
    db: &Connection,
    key: &ContextKey,
    scope: &str,
    name: &str,
    id: i64,
    at: i64,
    until: i64,
) -> Result<()> {
    db.execute("INSERT INTO api_rate_limit_events(created,page,scope,event,request,until,peak) SELECT ?,?,?,?,id,?,peak FROM api_request_metrics WHERE id=?",params![at,key.page,scope,name,until,id])?;
    Ok(())
}
fn evidence(scope: &str, key: &ContextKey, source: &str, m: &Metric, c: &Config) -> bool {
    if m.fault.is_some() || m.usage.wait > 0 || m.usage.peak.is_none_or(|v| v >= c.resume) {
        return false;
    }
    m.usage.samples.iter().any(|a| {
        let matches = if source == "header" {
            a.scope(&key.page) == scope
        } else if scope == APP && source != "legacy" {
            a.source == "x-app-usage"
        } else if scope.starts_with("page:") {
            a.source == "x-page-usage" || a.buc == "pages"
        } else {
            true
        };
        matches && a.relevant() && a.calls.is_some() && a.cpu.is_some() && a.wall.is_some()
    })
}
pub fn record(
    db: &mut Connection,
    k: &ContextKey,
    session: &str,
    m: &Metric,
    at: i64,
) -> Result<Option<&'static str>> {
    let tx = db.transaction()?;
    let c = config(&tx)?;
    let u = &m.usage;
    let previous = blocked(&tx, k)?;
    let rate = m.fault == Some(Fault::Rate);
    let samples: Vec<_> = u.samples.iter().filter(|x| x.relevant()).collect();
    let prior=tx.query_row("SELECT (SELECT peak FROM api_request_metrics WHERE page=? AND peak IS NOT NULL ORDER BY id DESC LIMIT 1)",[&k.page],|r|r.get::<_,Option<i64>>(0))?;
    tx.execute("INSERT INTO api_request_metrics(created,session,app_ref,page,account,token_kind,version,endpoint,category,method,job,queue,elapsed_ms,status,code,subcode,retry,success,throttle,subrequests,peak,calls,cpu,wall,retry_after,error) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",params![at,session,APP,k.page,k.account,if k.page.is_empty(){"User"}else{"Page"},"v27.0",k.endpoint,if m.recovery{"recovery"}else{k.category},if m.write{"DELETE"}else{"GET"},k.job,k.queue,m.elapsed,m.status,m.code,m.subcode,k.retry||m.recovery,m.fault.is_none(),rate,m.subrequests,u.peak,samples.iter().filter_map(|a|a.calls).max(),samples.iter().filter_map(|a|a.cpu).max(),samples.iter().filter_map(|a|a.wall).max(),u.retry,m.fault.map(Fault::state)])?;
    let id = tx.last_insert_rowid();
    let mut limits = BTreeMap::<String, (&str, i64)>::new();
    for a in &u.samples {
        let scope = a.scope(&k.page);
        tx.execute("INSERT INTO api_usage_snapshots(request,created,scope,source,object_id,buc,calls,cpu,wall,peak,minutes,relevant) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",params![id,at,scope,a.source,a.object,a.buc,a.calls,a.cpu,a.wall,a.peak(),a.minutes,a.relevant()])?;
        if !a.relevant() {
            continue;
        }
        if scope.starts_with("buc:") && !k.page.is_empty() {
            tx.execute(
                "INSERT OR IGNORE INTO api_scope_links VALUES(?,?)",
                params![k.page, scope],
            )?;
        }
        if c.level(a.peak()) >= 4 || a.minutes.unwrap_or(0) > 0 {
            limits.insert(scope, ("header", u.wait));
        }
    }
    if rate || u.retry > 0 {
        let scope = k.throttle_scope(m.code);
        if scope != "unknown" || limits.is_empty() {
            limits.entry(scope).or_insert(("error", u.wait));
        }
    }
    let mut notice = None;
    if m.recovery {
        for scope in &previous.scopes {
            let old = one(&tx, "SELECT * FROM api_cooldowns WHERE scope=?", [scope])?;
            let ok = at >= n(&old, "until") && evidence(scope, k, s(&old, "source"), m, &c);
            tx.execute(
                "INSERT INTO api_recovery_attempts(scope,created,request,result) VALUES(?,?,?,?)",
                params![scope, at, id, if ok { "Recovered" } else { "Waiting" }],
            )?;
            if ok {
                tx.execute("DELETE FROM api_cooldowns WHERE scope=?", [scope])?;
                event(&tx, k, scope, "Recovered", id, at, 0)?;
            } else {
                limits.entry(scope.clone()).or_insert(("retry", u.wait));
            }
        }
    }
    let mut review = false;
    for (scope, (source, mandatory)) in &limits {
        let old = rows(&tx, "SELECT * FROM api_cooldowns WHERE scope=?", [scope])?
            .pop()
            .unwrap_or_default();
        let attempt = n(&old, "attempt") + i64::from(m.recovery && previous.scopes.contains(scope));
        let explicit = rate || old["reason"] == "THROTTLED";
        let delay = if !explicit && attempt == 0 && *mandatory == 0 {
            c.cooldown
        } else {
            recovery_delay(
                attempt,
                &c,
                *mandatory,
                1 + i64::from(rand::random::<u8>() % 15),
            )
        };
        let until = n(&old, "until").max(at.saturating_add(delay));
        let manual = attempt >= c.recovery_limit
            || matches!(m.fault, Some(Fault::Token | Fault::Permission))
            || old["review"] == 1;
        review |= manual;
        let reason = if explicit { "THROTTLED" } else { "COOLDOWN" };
        tx.execute("INSERT INTO api_cooldowns VALUES(?,?,?,?,?,?,?) ON CONFLICT(scope) DO UPDATE SET until=excluded.until,updated=excluded.updated,attempt=excluded.attempt,reason=excluded.reason,source=CASE WHEN api_cooldowns.source='header' OR excluded.source='retry' THEN api_cooldowns.source ELSE excluded.source END,review=excluded.review",params![scope,until,at,attempt,reason,*source,manual])?;
        if old.is_null() || manual || rate {
            event(
                &tx,
                k,
                scope,
                if manual { "NeedsReview" } else { reason },
                id,
                at,
                until,
            )?;
        }
    }
    tx.execute(
        "INSERT OR IGNORE INTO api_schedule(page,level,stable,updated) VALUES(?,0,0,?)",
        params![k.page, at],
    )?;
    if m.recovery && limits.is_empty() && previous.active() {
        tx.execute(
            "UPDATE api_schedule SET level=3,stable=0,updated=? WHERE page=?",
            params![at, k.page],
        )?;
        notice = Some("Hạn mức phục hồi. Đang tăng tốc từng bước.");
    } else if m.fault.is_none() && u.peak.is_some_and(|x| x < c.resume) {
        tx.execute("UPDATE api_schedule SET level=max(0,level-(stable>=4)),stable=(stable+1)%5,updated=? WHERE page=?",params![at,k.page])?;
    } else {
        tx.execute("UPDATE api_schedule SET stable=0 WHERE page=?", [&k.page])?;
    }
    if k.manual || m.recovery {
        tx.execute(
            "UPDATE api_schedule SET last_probe=? WHERE page=?",
            params![at, k.page],
        )?;
    }
    if m.write {
        tx.execute(
            "UPDATE api_schedule SET last_delete=? WHERE page=?",
            params![at, k.page],
        )?;
    }
    if !previous.active() && !limits.is_empty() {
        let until = blocked(&tx, k)?.until;
        event(&tx, k, "policy", "Paused", id, at, until)?;
        notice = Some("Đã tự động tạm dừng để bảo vệ hạn mức.")
    }
    if rate && !previous.throttled {
        notice = Some("Meta đang giới hạn yêu cầu.")
    }
    if limits.is_empty() && c.level(u.peak) > c.level(prior) && c.level(u.peak) > 0 {
        event(&tx, k, "policy", "Slow", id, at, 0)?;
        notice = Some(if c.level(u.peak) >= 2 {
            "Cảnh báo mức sử dụng API. Đã giảm tốc."
        } else {
            "Đã giảm tốc theo mức sử dụng API."
        })
    }
    if review {
        notice = Some("Cần kiểm tra thủ công trước khi phục hồi.")
    }
    if m.fault == Some(Fault::Token) {
        notice = Some("Token hết hạn hoặc bị thu hồi.")
    }
    if m.fault == Some(Fault::Permission) {
        notice = Some("Meta từ chối quyền truy cập. Cần kiểm tra phân quyền.");
    }
    if id % 256 == 0 {
        maintain(&tx, at)?
    }
    tx.commit()?;
    Ok(notice)
}
pub fn maintain(db: &Connection, at: i64) -> Result<()> {
    let c = config(db)?;
    let cutoff = (at / 86400 - c.retention) * 86400;
    db.execute("INSERT OR REPLACE INTO api_daily SELECT created/86400,count(*),sum(subrequests),sum(success),sum(throttle),sum(method='DELETE' AND success=1),max(peak) FROM api_request_metrics WHERE created<? GROUP BY created/86400",[cutoff])?;
    for table in [
        "api_recovery_attempts",
        "api_rate_limit_events",
        "api_request_metrics",
        "api_quota_policies",
        "api_usage",
    ] {
        db.execute(&format!("DELETE FROM {table} WHERE created<?"), [cutoff])?;
    }
    db.execute("DELETE FROM api_daily WHERE day<?", [at / 86400 - 730])?;
    Ok(())
}

pub fn apply_threshold(db: &Connection, c: &Config, at: i64) -> Result<()> {
    // Tightening policy must latch existing fresh observations. Loosening never erases a block.
    db.execute("INSERT OR IGNORE INTO api_cooldowns(scope,until,updated,attempt,reason,source) SELECT scope,?1,?2,0,'COOLDOWN','header' FROM api_usage_snapshots WHERE id IN (SELECT max(id) FROM api_usage_snapshots WHERE relevant=1 AND peak IS NOT NULL GROUP BY scope) AND peak>=?3 AND created>=?4",params![at+c.cooldown,at,c.thresholds[3],at-rate::TTL])?;
    Ok(())
}
