use crate::*;

pub fn control(db: &mut Connection, arg: &Value) -> Result<()> {
    let id = n(arg, "queue");
    let action = s(arg, "action");
    let tx = db.transaction()?;
    let q = one(
        &tx,
        "SELECT * FROM queues WHERE id=? AND confirmed IS NOT NULL",
        [id],
    )?;
    let status = s(&q, "status");
    match action {
        "pause" | "stop" => {
            tx.execute("UPDATE deletion_queues SET status='Paused' WHERE (id=? OR ?='stop') AND status IN ('Pending','Running','WaitingRateLimit','WaitingNetwork','WaitingToken')",params![id,action])?;
        }
        "cancel" => {
            ensure!(n(&q, "pending") > 0, "Không còn bài đang chờ");
            tx.execute("UPDATE deletion_items SET status='Cancelled',updated=unixepoch() WHERE queue=? AND status='Pending'",[id])?;
            tx.execute(
                "UPDATE deletion_queues SET status='Cancelled',finished=unixepoch() WHERE id=?",
                [id],
            )?;
        }
        "up" | "down" => {
            ensure!(
                q["started"].is_null() && matches!(status, "Pending" | "Paused"),
                "Chỉ sắp xếp hàng chưa chạy"
            );
            let pos = n(&q, "position");
            let dest = if action == "up" { pos - 1 } else { pos + 1 };
            let job = n(&q, "job");
            let peer=one(&tx,"SELECT id FROM deletion_queues WHERE job=? AND position=? AND started IS NULL AND status IN ('Pending','Paused')",params![job,dest])?;
            tx.execute("UPDATE deletion_queues SET position=0 WHERE id=?", [id])?;
            tx.execute(
                "UPDATE deletion_queues SET position=? WHERE id=?",
                params![pos, n(&peer, "id")],
            )?;
            tx.execute(
                "UPDATE deletion_queues SET position=? WHERE id=?",
                params![dest, id],
            )?;
        }
        "resume" | "all" | "retry" => {
            let key = ContextKey::new(
                s(
                    &one(&tx, "SELECT page FROM scans WHERE id=?", [n(&q, "scan")])?,
                    "page",
                ),
                "post",
            );
            let lock = quota::blocked(&tx, &key)?;
            ensure!(
                !lock.active(),
                "Chưa đủ điều kiện tiếp tục. Kiểm tra hạn mức sau thời gian chờ."
            );
            if action == "retry" {
                ensure!(
                    matches!(status, "Failed" | "CompletedWithErrors" | "NeedsReview"),
                    "Chưa thể thử lại"
                );
                // Older versions used the same text for rejected reads and writes.
                // Only reopen these failures when the recorded errors were reads.
                let changed = tx.execute(
                    "UPDATE deletion_items SET status='Pending',attempts=0 WHERE queue=?1 AND
                     (status='NeedsReview' OR (status='Failed' AND
                       (error IN (?2,?3,?4) OR error LIKE '[DOTO-META-NETWORK] %'
                        OR error LIKE '[DOTO-META-TEMPORARY] %' OR error LIKE '[DOTO-META-RATE] %'
                        OR error LIKE 'Không đọc được bài để đối chiếu.%'
                        OR error LIKE '[DOTO-META-UNSUPPORTED] Không đọc được bài để đối chiếu.%'
                        OR (error=?5 AND EXISTS(SELECT 1 FROM api_request_metrics
                            WHERE queue=?1 AND category='preflight' AND code=100)
                          AND NOT EXISTS(SELECT 1 FROM api_request_metrics
                            WHERE queue=?1 AND method='DELETE' AND success=0)))))",
                    params![
                        id,
                        Fault::Network.message(),
                        Fault::Temporary.message(),
                        Fault::Rate.message(),
                        Fault::Unsupported.message()
                    ],
                )?;
                ensure!(changed > 0, "Không có lỗi đủ điều kiện thử lại");
            } else {
                ensure!(
                    (matches!(status, "Pending" | "Paused" | "WaitingToken" | "Failed")
                        || status == "NeedsReview" && n(&q, "review") == 0)
                        && n(&q, "pending") > 0,
                    "Không có bài có thể tiếp tục"
                )
            }
            tx.execute(
                "UPDATE deletion_jobs SET finished=NULL WHERE id=?",
                [n(&q, "job")],
            )?;
            tx.execute("UPDATE deletion_queues SET status='Pending',finished=NULL,error='' WHERE id=? OR (job=? AND ?='all' AND status IN ('Paused','WaitingToken'))",params![id,n(&q,"job"),action])?;
        }
        _ => bail!("Thao tác không hợp lệ"),
    }
    if action == "cancel" {
        tx.execute("UPDATE deletion_jobs SET finished=unixepoch() WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM deletion_queues WHERE job=?1 AND finished IS NULL)",[n(&q,"job")])?;
    }
    audit(&tx, action, id)?;
    tx.commit()?;
    Ok(())
}

fn wait_for_token(db: &Connection, page: &str, error: &str) -> Result<()> {
    db.execute(
        "UPDATE deletion_queues SET status='WaitingToken',error=?1
         WHERE status IN ('Pending','Running','WaitingRateLimit','WaitingNetwork')
           AND job IN (SELECT j.id FROM deletion_jobs j JOIN scan_sessions s ON s.id=j.scan
                       WHERE j.confirmed IS NOT NULL AND s.page=?2)
           AND EXISTS(SELECT 1 FROM deletion_items WHERE queue=deletion_queues.id AND status='Pending')",
        params![error, page],
    )?;
    Ok(())
}

pub fn retry_changed(db: &mut Connection, arg: &Value) -> Result<i64> {
    ensure!(
        arg["postConsent"] == true,
        "[DOTO-POST-CONSENT] Chưa xác nhận xóa bài đã thay đổi."
    );
    let queue = n(arg, "queue");
    let post = s(arg, "post");
    let tx = db.transaction()?;
    let row = one(&tx, "SELECT q.job,j.page_id,s.page FROM deletion_queues q
        JOIN deletion_jobs j ON j.id=q.job JOIN scans s ON s.id=j.scan
        WHERE q.id=? AND q.status='CompletedWithErrors' AND j.confirmed IS NOT NULL
        AND NOT EXISTS(SELECT 1 FROM deletion_queues sibling WHERE sibling.job=q.job AND sibling.status='NeedsReview')", [queue])?;
    ensure!(
        scanner::valid_post(post, s(&row, "page_id")),
        "[DOTO-POST-PAGE] Bài không thuộc Fanpage đã xác nhận."
    );
    let key = ContextKey::new(s(&row, "page"), "post");
    ensure!(
        key.page == s(&row, "page_id"),
        "[DOTO-POST-PAGE] Fanpage trong hàng đợi đã thay đổi."
    );
    ensure!(
        !quota::blocked(&tx, &key)?.active(),
        "[DOTO-META-RATE] Chờ hạn mức trước khi xác nhận lại."
    );
    let changed = tx.execute(
        "UPDATE deletion_items SET status='Pending',accept_changed=1,
        attempts=0,error='',updated=unixepoch() WHERE queue=?1 AND post=?2 AND status='Skipped'
        AND error LIKE '[DOTO-POST-CHANGED] %'
        AND NOT EXISTS(SELECT 1 FROM deletion_items other WHERE other.post=?2 AND other.queue<>?1
        AND other.status NOT IN ('Cancelled','Failed','Skipped','Draft'))",
        params![queue, post],
    )?;
    ensure!(
        changed == 1,
        "[DOTO-POST-RETRY] Bài không còn đủ điều kiện xác nhận lại."
    );
    tx.execute(
        "UPDATE deletion_queues SET status='Pending',finished=NULL,error='' WHERE id=?",
        [queue],
    )?;
    tx.execute(
        "UPDATE deletion_jobs SET finished=NULL WHERE id=?",
        [n(&row, "job")],
    )?;
    audit(&tx, "Xác nhận lại bài đã thay đổi", post)?;
    tx.commit()?;
    Ok(queue)
}

pub fn resume_with_token(db: &Connection, page: &str) -> Result<usize> {
    let changed = db.execute(
        "UPDATE deletion_queues SET status='Pending',error='',finished=NULL
         WHERE status='WaitingToken'
           AND job IN (SELECT j.id FROM deletion_jobs j JOIN scan_sessions s ON s.id=j.scan
                       WHERE j.confirmed IS NOT NULL AND s.page=?1)
           AND EXISTS(SELECT 1 FROM deletion_items WHERE queue=deletion_queues.id AND status='Pending')
           AND NOT EXISTS(SELECT 1 FROM deletion_items WHERE queue=deletion_queues.id AND status IN ('Sending','NeedsReview'))
           AND NOT EXISTS(SELECT 1 FROM deletion_queues sibling WHERE sibling.job=deletion_queues.job AND sibling.status='NeedsReview')",
        [page],
    )?;
    Ok(changed)
}
fn finish(db: &Connection, id: i64, job: i64, rest: i64) -> Result<()> {
    db.execute("UPDATE deletion_queues SET finished=unixepoch(),status=CASE WHEN EXISTS(SELECT 1 FROM deletion_items WHERE queue=?1 AND status='NeedsReview') THEN 'NeedsReview' WHEN EXISTS(SELECT 1 FROM deletion_items WHERE queue=?1 AND status IN ('Skipped','Failed')) THEN 'CompletedWithErrors' ELSE 'Completed' END WHERE id=?1 AND status='Running'",[id])?;
    db.execute("UPDATE deletion_jobs SET finished=unixepoch() WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM deletion_queues WHERE job=?1 AND finished IS NULL)",[job])?;

    db.execute(
        "UPDATE deletion_queues SET due=max(due,unixepoch()+?) WHERE status='Pending'",
        [rest],
    )?;
    Ok(())
}
enum Outcome {
    Success,
    Skipped(String),
    Deferred,
}

fn handle(
    db: &mut Connection,
    q: &Value,
    item: &Value,
    res: Result<Outcome, Fault>,
    request: &graph::RequestDiagnostic,
    managed: bool,
) -> Result<()> {
    let tx = db.transaction()?;
    let id = n(q, "id");
    let post = s(item, "post");
    let attempts = n(item, "attempts") + 1;
    let c = config(&tx)?;
    let ctx = ContextKey::queue(q);
    let status = quota::status(&tx, &ctx, now())?;
    let mut due = (now() + status.policy.delay).max(status.block.until);
    let mut state = "Running";
    let mut error = String::new();
    let mut token_error = String::new();
    let preserve_attempts = matches!(res, Err(Fault::Token | Fault::Interrupted | Fault::Admin));
    let result = match res {
        Ok(Outcome::Success) => "Success",
        Ok(Outcome::Deferred) => return Ok(()),
        Ok(Outcome::Skipped(reason)) => {
            error = reason;
            "Skipped"
        }
        Err(f) => {
            error = request.format(f, f.message());
            match f {
                Fault::Unknown => {
                    state = "NeedsReview";
                    "NeedsReview"
                }
                Fault::Token => {
                    // Authentication failures don't consume retries or erase earlier error evidence.
                    token_error = error;
                    error = s(item, "error").to_owned();
                    state = "WaitingToken";
                    "Pending"
                }
                Fault::Permission | Fault::Storage => {
                    state = "Failed";
                    "Failed"
                }
                Fault::Unsupported => {
                    let sent = one(
                        &tx,
                        "SELECT status FROM deletion_items WHERE queue=? AND post=?",
                        params![id, post],
                    )?["status"]
                        == "Sending";
                    let stage = if sent {
                        "Meta từ chối xóa bài"
                    } else {
                        "Không đọc được bài để đối chiếu. Chưa gửi lệnh xóa"
                    };
                    error = request.format(f, stage);
                    if !s(item, "error").is_empty() {
                        state = "NeedsReview";
                        "NeedsReview"
                    } else {
                        state = "Failed";
                        "Failed"
                    }
                }
                Fault::Rate => {
                    state = "WaitingRateLimit";
                    "Pending"
                }
                Fault::Interrupted | Fault::Admin => {
                    error = s(item, "error").to_owned();
                    if q["status"] == "Cancelled" {
                        "Cancelled"
                    } else {
                        "Pending"
                    }
                }
                Fault::Network | Fault::Temporary => {
                    if attempts <= c.retries {
                        state = f.state();
                        due = due.max(now() + backoff(attempts)).max(status.block.until);
                        "Pending"
                    } else {
                        state = "Failed";
                        "Failed"
                    }
                }
            }
        }
    };
    if result == "Success" {
        let done = n(q, "group_done") + 1;
        let complete = done >= status.policy.cap && status.policy.cap > 0;
        if complete {
            due = due.max(now() + status.policy.rest);
        }
        tx.execute("UPDATE deletion_queues SET last_action=?,group_done=?,group_no=group_no+?,group_cap=? WHERE id=?",params![now(),if complete{0}else{done},complete,status.policy.cap,id])?;
    }
    if status.block.active() && state == "Running" {
        state = "WaitingRateLimit";
    }
    let cancelled =
        one(&tx, "SELECT status FROM deletion_queues WHERE id=?", [id])?["status"] == "Cancelled";
    let result = if result == "Pending" && cancelled {
        "Cancelled"
    } else {
        result
    };
    let attempts = if preserve_attempts {
        n(item, "attempts")
    } else {
        attempts
    };
    if managed {
        let diagnostic = if state == "WaitingToken" {
            &token_error
        } else {
            &error
        };
        if !diagnostic.is_empty() && !matches!(result, "Cancelled" | "Success") {
            let _ = telemetry::record(&tx, "queue", diagnostic, id);
        }
    }
    tx.execute("UPDATE deletion_items SET status=?,attempts=?,error=?,updated=unixepoch() WHERE queue=? AND post=? AND status IN ('Sending','Pending')",params![result,attempts,error,id,post])?;
    tx.execute("UPDATE deletion_queues SET status=CASE WHEN status='Running' OR ?1='NeedsReview' THEN ?1 ELSE status END,due=?2,error=?3 WHERE id=?4",params![state,due,error,id])?;
    if state == "WaitingToken" {
        // If Pause/Cancel won the race, retain the operator's decision.
        if one(&tx, "SELECT status FROM deletion_queues WHERE id=?", [id])?["status"]
            == "WaitingToken"
        {
            wait_for_token(&tx, s(q, "page"), &token_error)?;
        }
    } else if matches!(state, "Failed" | "NeedsReview") {
        tx.execute(
            "UPDATE deletion_queues SET status='Paused' WHERE status='Pending'",
            [],
        )?;
    }
    if one(&tx,"SELECT count(*) left_count FROM deletion_items WHERE queue=? AND status IN ('Sending','Pending')",[id])?["left_count"]==0 {
 tx.execute("UPDATE deletion_queues SET status='Running' WHERE id=? AND status='Paused'",[id])?;
 tx.execute("UPDATE deletion_queues SET finished=unixepoch() WHERE id=? AND status IN ('Failed','NeedsReview')",[id])?;
 let job=n(q,"job");
 tx.execute("UPDATE deletion_jobs SET finished=unixepoch() WHERE id=?1 AND NOT EXISTS(SELECT 1 FROM deletion_queues WHERE job=?1 AND finished IS NULL)",[job])?;
 }
    audit(&tx, result, post)?;
    tx.commit()?;
    Ok(())
}
async fn check_snapshot(
    app: &App,
    key: &ContextKey,
    token: &str,
    item: &Value,
    accept_changed: bool,
) -> Result<Option<String>, Fault> {
    let post = s(item, "post");
    if !scanner::valid_post(post, &key.page) {
        return Ok(Some(
            "[DOTO-POST-PAGE] ID bài trong hàng đợi không thuộc Fanpage đã xác nhận.".into(),
        ));
    }
    // Old outside-range rows omitted the original eligibility reason.
    let verify_identity_only =
        accept_changed && s(item, "reason") != scanner::LEGACY_OUTSIDE_REASON;
    let fields = if verify_identity_only {
        "id,from{id}"
    } else {
        scanner::FIELDS
    };
    let current = app
        .send(key, token, post, &[("fields", fields)], false)
        .await?;
    if current["id"] != post {
        return Ok(Some(
            "[DOTO-POST-ID] Meta trả về ID khác với bài đã xác nhận.".into(),
        ));
    }
    if s(&current["from"], "id") != key.page {
        return Ok(Some(
            "[DOTO-POST-OWNER] Meta chưa xác minh bài thuộc Fanpage đã xác nhận.".into(),
        ));
    }
    if verify_identity_only {
        return Ok(None);
    }
    let parsed = match scanner::parse(&current, &key.page) {
        Ok(Some(entry)) => entry,
        Ok(None) => {
            return Ok(Some(
                "[DOTO-POST-NO-VIDEO] Meta hiện không trả về tệp video của bài này.".into(),
            ))
        }
        Err(_) => {
            return Ok(Some(
                "[DOTO-POST-DATA] Dữ liệu bài Meta trả về không đủ để đối chiếu.".into(),
            ))
        }
    };
    if !s(&parsed, "reason").is_empty() {
        return Ok(Some(format!(
            "[DOTO-POST-INELIGIBLE] {}.",
            s(&parsed, "reason")
        )));
    }
    if accept_changed || parsed["signature"] == item["signature"] {
        return Ok(None);
    }
    let old = serde_json::from_str::<[Value; 8]>(s(item, "signature"));
    let live = serde_json::from_str::<[Value; 8]>(s(&parsed, "signature"));
    let (Ok(old), Ok(live)) = (old, live) else {
        return Ok(Some(
            "[DOTO-POST-SNAPSHOT] Dữ liệu đã quét không đọc được. Hãy quét lại.".into(),
        ));
    };
    let fields = [
        "ID bài",
        "ngày đăng",
        "loại tệp",
        "ID tệp",
        "nội dung bài",
        "tiêu đề tệp",
        "loại video",
        "cấu trúc tệp",
    ];
    let changes: Vec<_> = fields
        .into_iter()
        .zip(old.iter().zip(live.iter()))
        .filter_map(|(field, (saved, current))| (saved != current).then_some(field))
        .collect();
    if changes.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "[DOTO-POST-CHANGED] Đã thay đổi {}. Hãy quét lại và xác nhận bài nếu vẫn muốn xóa.",
        changes.join(", ")
    )))
}

// Read one confirmed item without changing the queue or entering the write path.
pub async fn check_post(app: &App, arg: &Value) -> Result<Value> {
    let item = one(
        &app.db(),
        "SELECT i.post,t.signature,t.reason,s.page FROM deletion_items i
         JOIN deletion_queues q ON q.id=i.queue JOIN deletion_jobs j ON j.id=q.job
         JOIN scans s ON s.id=j.scan JOIN deletion_snapshots t ON t.scan=s.id AND t.post=i.post AND t.outside=j.outside
         WHERE i.queue=? AND i.post=? AND j.confirmed IS NOT NULL AND i.status IN ('Failed','Skipped')",
        params![n(arg, "queue"), s(arg, "post")],
    )?;
    let page = s(&item, "page");
    let mut key = ContextKey::new(page, "post");
    key.category = "verify_post";
    let request = graph::RequestDiagnostic::default();
    key.diagnostic = Some(request.clone());
    let token = accounts::token(app, &accounts::page_key(app, page)?)?;
    let issue = check_snapshot(app, &key, &token, &item, false)
        .await
        .map_err(|f| anyhow!(request.format(f, f.message())))?;
    Ok(json!({"matches": issue.is_none(), "issue": issue}))
}

async fn execute(
    app: &App,
    q: &Value,
    item: &Value,
    request: &graph::RequestDiagnostic,
) -> Result<Outcome, Fault> {
    let post = s(item, "post");
    let page = s(q, "page");
    let mut key = ContextKey::queue(q);
    key.diagnostic = Some(request.clone());
    key.retry = n(item, "attempts") > 0 || !s(item, "error").is_empty();
    key.category = "preflight";
    if !scanner::valid_post(post, s(q, "page_id")) || key.page != s(q, "page_id") {
        return Ok(Outcome::Skipped(
            "[DOTO-POST-PAGE] Bài trong hàng đợi không thuộc Fanpage đã xác nhận.".into(),
        ));
    }
    let token = accounts::token(app, &accounts::page_key(app, page)?)?;
    if let Some(reason) =
        check_snapshot(app, &key, &token, item, item["accept_changed"] == 1).await?
    {
        return Ok(Outcome::Skipped(reason));
    }
    {
        let db = app.db();
        let status = quota::status(&db, &key, now()).map_err(|_| Fault::Storage)?;
        if status.block.active() {
            return Err(Fault::Rate);
        }
        let cap = status.policy.cap;
        if n(q, "group_done") >= cap {
            db.execute("UPDATE deletion_queues SET group_done=0,group_no=group_no+1,due=?,group_cap=? WHERE id=?",params![now()+status.policy.rest,cap,key.queue]).map_err(|_|Fault::Storage)?;
            return Ok(Outcome::Deferred);
        }
        if db.execute("UPDATE deletion_items SET status='Sending' WHERE queue=?1 AND post=?2 AND status='Pending' AND EXISTS(SELECT 1 FROM deletion_queues WHERE id=?1 AND status='Running')",params![key.queue,post]).map_err(|_|Fault::Storage)?==0{return Ok(Outcome::Deferred)}
    }
    key.category = "delete";
    app.send(&key, &token, post, &[], true).await?;
    Ok(Outcome::Success)
}
enum Work {
    Stop,
    Wait(i64),
    Next,
    Execute(Value, Value),
}
fn next_work(app: &App, only: Option<i64>) -> Result<Work> {
    let mut db = app.db();
    let tx = db.transaction()?;
    let Some(mut q)=rows(&tx,"SELECT q.*,s.page,j.page_id,j.scan,j.outside FROM deletion_queues q JOIN deletion_jobs j ON j.id=q.job JOIN scans s ON s.id=j.scan WHERE (?1 IS NULL OR q.id=?1) AND j.confirmed IS NOT NULL AND q.status IN ('Pending','Running','WaitingRateLimit','WaitingNetwork') ORDER BY q.status='Pending',job,position LIMIT 1",[only])?.pop() else{return Ok(Work::Stop)};
    let ctx = ContextKey::queue(&q);
    let id = ctx.queue;
    let status = quota::status(&tx, &ctx, now())?;
    let b = status.block;
    let table = plan::scan_table(q["outside"] == 1);
    let item=rows(&tx,&format!("SELECT i.*,t.signature,t.reason FROM deletion_items i JOIN {table} t ON t.scan=? AND t.post=i.post WHERE queue=? AND status='Pending' ORDER BY i.rowid LIMIT 1"),params![n(&q,"scan"),id])?.pop();
    if item.is_none() {
        tx.execute(
            "UPDATE deletion_queues SET status='Running' WHERE id=?",
            [id],
        )?;
        finish(&tx, id, n(&q, "job"), status.policy.rest)?;
        tx.commit()?;
        app.changed();
        return Ok(Work::Next);
    }
    let deadline = accounts::token_deadline(&tx, s(&q, "page"))?;
    if deadline.is_some_and(|at| at <= now()) {
        wait_for_token(&tx, s(&q, "page"), &Fault::Token.to_string())?;
        tx.commit()?;
        app.changed();
        return Ok(Work::Next);
    }
    let auto = config(&tx)?.auto_recover;
    let manual = b.review || b.active() && !auto;
    let previous = tx.query_row(
        "SELECT coalesce((SELECT last_delete FROM api_schedule WHERE page=?),0)",
        [&ctx.page],
        |r| r.get::<_, i64>(0),
    )?;
    let mut due = n(&q, "due")
        .max(b.until)
        .max(previous + status.policy.delay);
    if !b.active() && n(&q, "group_done") >= status.policy.cap {
        due = due.max(n(&q, "last_action") + status.policy.rest);
        tx.execute(
            "UPDATE deletion_queues SET group_done=0,group_no=group_no+1 WHERE id=?",
            [id],
        )?;
        q["group_done"] = json!(0);
        q["group_no"] = json!(n(&q, "group_no") + 1)
    }
    let state = if manual {
        "NeedsReview"
    } else if b.active() {
        "WaitingRateLimit"
    } else if due > now() && q["status"] == "WaitingNetwork" {
        "WaitingNetwork"
    } else {
        "Running"
    };
    let cap = status.policy.cap.max(1);
    q["group_cap"] = json!(cap);
    let changed=tx.execute("UPDATE deletion_queues SET status=?1,due=?2,started=coalesce(started,unixepoch()),group_cap=?4,error=CASE WHEN ?1='NeedsReview' THEN '[DOTO-META-RATE] Kiểm tra hạn mức thủ công trước khi tiếp tục' WHEN ?1='WaitingRateLimit' THEN '[DOTO-META-RATE] Đang chờ hạn mức Meta' WHEN ?1='Running' THEN '' ELSE error END WHERE id=?3 AND (status<>?1 OR due<>?2 OR group_cap<>?4)",params![state,due,id,cap])?;
    if manual {
        tx.execute(
            "UPDATE deletion_queues SET status='Paused' WHERE status='Pending'",
            [],
        )?;
    }
    tx.commit()?;
    if changed > 0 {
        app.changed()
    }
    if manual {
        return Ok(Work::Stop);
    }
    if due > now() {
        return Ok(Work::Wait(deadline.map_or(due, |at| due.min(at))));
    }
    if b.active() {
        db.execute(
            "UPDATE deletion_queues SET status='Running' WHERE id=? AND status='WaitingRateLimit'",
            [id],
        )?;
    }
    Ok(Work::Execute(q, item.unwrap()))
}
pub async fn run(app: &App) -> Result<()> {
    run_scoped(app, None).await
}

pub async fn run_scoped(app: &App, only: Option<i64>) -> Result<()> {
    loop {
        match next_work(app, only)? {
            Work::Stop => return Ok(()),
            Work::Next => continue,
            Work::Wait(due) => app.wait_until(due).await,
            Work::Execute(q, item) => {
                let request = graph::RequestDiagnostic::default();
                let result = execute(app, &q, &item, &request).await;
                let waiting_admin = matches!(result, Err(Fault::Admin));
                if !matches!(result, Ok(Outcome::Deferred)) {
                    handle(
                        &mut app.db(),
                        &q,
                        &item,
                        result,
                        &request,
                        app.access.is_some(),
                    )?;
                    app.changed();
                }
                if waiting_admin {
                    app.wait_until(now() + 5).await;
                }
            }
        }
    }
}
