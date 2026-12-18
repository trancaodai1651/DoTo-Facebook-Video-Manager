use crate::*;
use quota::Status;
const STATS:&str="SELECT count(*) http,coalesce(sum(subrequests),0) subrequests,coalesce(sum(session=?1),0) session,coalesce(sum(created>=?2-300),0) m5,coalesce(sum(created>=?2-3600),0) h1,coalesce(sum(created>=?2-86400),0) h24,coalesce(sum(created>=?2-604800),0) d7,coalesce(sum(method='GET'),0) reads,coalesce(sum(method='DELETE'),0) writes,coalesce(sum(retry),0) retries,coalesce(sum(success),0) success,coalesce(sum(1-success),0) failed,coalesce(sum(throttle),0) limits,(SELECT count(*) FROM api_rate_limit_events WHERE event='Paused' AND (?3='' OR page=?3)) pauses FROM api_request_metrics WHERE (?3='' OR page=?3)";
const SERIES:&str="SELECT (created/?1)*?1 bucket,count(*) requests,max(peak) peak,max(calls) calls,max(cpu) cpu,max(wall) wall,sum(throttle) limits,sum(method='DELETE' AND success=1) deleted FROM api_request_metrics WHERE (?2='' OR page=?2) AND created>=?3 GROUP BY bucket ORDER BY bucket";
fn estimate(
    db: &Connection,
    k: &ContextKey,
    status: &Status,
    c: &Config,
    at: i64,
) -> Result<Value> {
    if status.state != "FRESH" || status.block.active() {
        return Ok(Value::Null);
    }
    // Compare only successive observations from the same scope, endpoint and method.
    let history=rows(db,"SELECT m.created,m.method,m.endpoint,s.scope,s.peak FROM api_request_metrics m JOIN api_usage_snapshots s ON s.request=m.id WHERE m.page=? AND m.account=? AND m.success=1 AND m.created>=? AND s.relevant=1 AND s.peak IS NOT NULL ORDER BY m.id DESC LIMIT 500",params![k.page,k.account,at-3600])?;
    let mut series = HashMap::<(String, String, String), (i64, i64, i64, f64, f64)>::new();
    for r in history.iter().rev() {
        let t = n(r, "created");
        let p = n(r, "peak");
        let e = series
            .entry((
                s(r, "method").into(),
                s(r, "endpoint").into(),
                s(r, "scope").into(),
            ))
            .or_insert((0, p, t, 0., 0.));
        if e.2 > 0 && t - e.2 <= 120 && p >= e.1 && p - e.1 <= 10 {
            let delta = (p - e.1) as f64;
            e.0 += 1;
            e.3 = 0.2 * delta + 0.8 * e.3;
            e.4 = 0.2 * (delta - e.3).abs() + 0.8 * e.4;
        }
        e.1 = p;
        e.2 = t;
    }
    let mut deltas = Vec::new();
    let mut best = None;
    for ((method, endpoint, scope), (count, peak, time, avg, dev)) in series {
        if count < 10 || at - time > rate::TTL || avg < 0.02 || dev > avg * 2.0 {
            continue;
        }
        deltas.push(
            json!({"method":method,"endpoint":endpoint,"scope":scope,"delta":avg,"samples":count}),
        );
        if method == "DELETE" && endpoint == "post" && status.peak == Some(peak) {
            let gap = (c.thresholds[3] - peak).max(0) as f64;
            let low = (gap / (avg + dev)).floor() as i64;
            let high = (gap / (avg - dev).max(avg / 2.)).ceil() as i64;
            if best.as_ref().is_none_or(|v: &Value| n(v, "low") > low) {
                best = Some(
                    json!({"low":low,"high":high,"confidence":if count>=30&&dev<avg*0.5{"Vừa"}else{"Thấp"}}),
                )
            }
        }
    }
    Ok(json!({"trends":deltas,"range":best}))
}
pub fn dashboard(app: &App, arg: &Value) -> Result<Value> {
    let db = app.db();
    let at = now();
    let c = config(&db)?;
    let window = match n(arg, "window") {
        v @ (300 | 900 | 3600 | 21600 | 86400 | 604800 | 2592000) => v,
        _ => 3600,
    };
    let page = s(arg, "page");
    let k = ContextKey::new(page, "post");
    let mut status = quota::status(&db, &k, at)?;
    let scan_key = ContextKey::new(page, "published_posts");
    let scan = quota::blocked(&db, &scan_key)?;
    if scan.active() && !status.block.active() {
        status = quota::status(&db, &scan_key, at)?;
    }
    let active=rows(&db,"SELECT q.id,q.job,q.group_no,q.group_done,q.due,q.status,j.total,j.size,(SELECT count(*) FROM deletion_items i JOIN deletion_queues t ON i.queue=t.id WHERE t.job=j.id AND i.status IN ('Pending','Sending')) remaining FROM deletion_queues q JOIN deletion_jobs j ON q.job=j.id JOIN scan_sessions s ON s.id=j.scan WHERE s.page=? AND j.confirmed IS NOT NULL AND q.status NOT IN ('Completed','CompletedWithErrors','Cancelled') ORDER BY q.status IN ('Running','WaitingRateLimit','WaitingNetwork') DESC,q.job,q.position LIMIT 1",[page])?.pop();
    let count = n(arg, "total").max(0).max(if arg.get("total").is_none() {
        active.as_ref().map_or(0, |q| n(q, "remaining"))
    } else {
        0
    });
    let policy = &status.policy;
    let eta = if policy.cap == 0 || count == 0 {
        None
    } else {
        let size = active
            .as_ref()
            .filter(|_| arg.get("total").is_none())
            .map(|q| n(q, "size"))
            .unwrap_or(c.size()?)
            .max(1);
        let groups = (count / size) * ((size + policy.cap - 1) / policy.cap)
            + (count % size + policy.cap - 1) / policy.cap;
        Some(
            (count - 1)
                .saturating_mul(policy.delay)
                .saturating_add((groups - 1).saturating_mul((policy.rest - policy.delay).max(0))),
        )
    };
    let stats = one(&db, STATS, params![&app.session, at, k.page])?;
    let series = rows(&db, SERIES, params![window / 60, k.page, at - window])?;
    let events=rows(&db,"SELECT event,created,scope,until,peak FROM api_rate_limit_events WHERE (page=?1 OR ?1='' OR scope='app:*') ORDER BY id DESC LIMIT 15",[&k.page])?;
    let estimate = estimate(&db, &k, &status, &c, at)?;
    let recent=rows(&db,"SELECT created,version,token_kind,status,code,subcode,category,method,elapsed_ms FROM api_request_metrics WHERE page=?1 OR ?1='' ORDER BY id DESC LIMIT 1",[&k.page])?.pop();
    let observed = db.query_row(
        "SELECT count(*) FROM api_request_metrics WHERE page=? AND method='DELETE' AND created>=?",
        params![k.page, at - 60],
        |r| r.get::<_, i64>(0),
    )?;
    Ok(
        json!({"status":status,"stats":stats,"series":series,"events":events,"estimate":estimate,"eta":eta,"active":active,"recent":recent,"observed":observed,"now":at,"ttl":rate::TTL,"threshold":c.thresholds[3],"window":window,"retention":c.retention}),
    )
}
