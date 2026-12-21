use crate::*;
use chrono::{DateTime, NaiveDate};
pub const LEGACY_OUTSIDE_REASON: &str = "Ngoài khoảng ngày đã chọn";
pub const FIELDS:&str="id,created_time,from{id},status_type,message,full_picture,attachments{type,media_type,title,target,subattachments{type,media_type,target}}";
pub fn bounds(start: &str, end: &str) -> Result<(i64, i64)> {
    if start.is_empty() && end.is_empty() {
        return Ok((0, i64::MAX));
    }
    let date = |v: &str| -> Result<i64> {
        Ok(NaiveDate::parse_from_str(v, "%Y-%m-%d")
            .context("Ngày không hợp lệ")?
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp()
            - 25200)
    };
    let a = date(start)?;
    let b = date(end)? + 86400;
    ensure!(a < b, "Ngày bắt đầu phải trước hoặc bằng ngày kết thúc");
    Ok((a, b))
}
pub fn start(app: &App, arg: &Value) -> Result<i64> {
    let page = s(arg, "page");
    accounts::page_key(app, page)?;
    let empty = s(arg, "start").is_empty() && s(arg, "end").is_empty();
    ensure!(
        match s(arg, "scope") {
            "all" => empty,
            "range" => !empty,
            "" => true, // Existing web clients send dates only.
            _ => false,
        },
        "[DOTO-SCAN-RANGE] Hãy chọn khoảng ngày hoặc chọn Toàn thời gian."
    );
    bounds(s(arg, "start"), s(arg, "end"))?;
    let db = app.db();
    let size = config(&db)?.size()?;
    db.execute(
        "INSERT INTO scan_sessions(page,start,end,size,include_outside) VALUES(?,?,?,?,?)",
        params![
            page,
            s(arg, "start"),
            s(arg, "end"),
            size,
            !empty && arg["includeOutside"] == true
        ],
    )?;
    let id = db.last_insert_rowid();
    audit(&db, "Bắt đầu quét", id)?;
    Ok(id)
}
pub fn valid_post(post: &str, page: &str) -> bool {
    post.split_once('_')
        .is_some_and(|(a, b)| a == page && numeric(a) && numeric(b))
}
pub fn parse(p: &Value, page: &str) -> Result<Option<Value>> {
    let Some(at) = p["attachments"]["data"].as_array() else {
        return Ok(None);
    };
    let mut media = vec![];
    let mut mixed = at.len() != 1 || !p["attachments"]["paging"]["next"].is_null();
    for item in at {
        if let Some(sub) = item["subattachments"]["data"].as_array() {
            mixed = true;
            media.extend(sub.iter())
        } else {
            media.push(item)
        }
    }
    let videos: Vec<_> = media
        .iter()
        .filter(|a| {
            s(a, "media_type") == "video"
                || s(a, "type").contains("video")
                || s(a, "type").contains("reel")
        })
        .collect();
    let Some(first) = videos.first() else {
        return Ok(None);
    };
    let post = s(p, "id");
    ensure!(valid_post(post, page), "Post ID không thuộc Fanpage");
    let ts = DateTime::parse_from_rfc3339(s(p, "created_time"))
        .or_else(|_| DateTime::parse_from_str(s(p, "created_time"), "%Y-%m-%dT%H:%M:%S%z"))
        .context("Không đọc được ngày đăng")?
        .timestamp();
    let typ = s(first, "type");
    let target = s(&first["target"], "id");
    let kind = if typ.contains("reel") {
        "Reel"
    } else if typ.contains("live") && typ.contains("complete") {
        "LiveEnded"
    } else if typ.contains("live") {
        "Live"
    } else if mixed {
        "Post"
    } else {
        "Video"
    };
    let allowed = videos.iter().all(|a| {
        matches!(
            s(a, "type"),
            "video_inline"
                | "video_autoplay"
                | "video"
                | "reel"
                | "video_reel"
                | "video_live_complete"
        ) && numeric(s(&a["target"], "id"))
    });
    let reason = if s(&p["from"], "id") != page || s(p, "status_type") != "added_video" {
        "Chưa xác minh sở hữu hoặc bài chia sẻ"
    } else if !allowed || kind == "Live" {
        "Live hoặc loại chưa xác định"
    } else if mixed {
        "Bài hỗn hợp · chỉ xem"
    } else {
        ""
    };
    let title = s(first, "title");
    let msg = s(p, "message");
    Ok(Some(
        json!({"post":post,"kind":kind,"video":if kind=="Video"{target}else{""},"reel":if kind=="Reel"{target}else{""},"live":if kind=="LiveEnded"{target}else{""},"title":if title.is_empty(){msg.chars().take(90).collect::<String>()}else{title.into()},"description":msg,"published":ts,"thumb":thumbnail(s(p,"full_picture")),"mixed":mixed,"reason":reason,"duration":first["length"],"views":first["views"],"signature":json!([post,ts,typ,target,msg,title,kind,mixed]).to_string()}),
    ))
}
pub fn store_page(db: &mut Connection, scan: &Value, v: &Value) -> Result<bool> {
    let id = n(scan, "id");
    let page = s(scan, "page_id");
    let (a, b) = bounds(s(scan, "start"), s(scan, "end"))?;
    let include_outside = n(scan, "include_outside") == 1;
    let tx = db.transaction()?;
    let mut counts = [0_i64; 4];
    for p in v["data"]
        .as_array()
        .context("Phản hồi thiếu danh sách bài viết")?
    {
        let Some(item) = parse(p, page)? else {
            continue;
        };
        let outside = !(a..b).contains(&n(&item, "published"));
        if outside && !include_outside {
            continue;
        }
        let insert = if outside {
            "INSERT OR IGNORE INTO scan_outside VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"
        } else {
            "INSERT OR IGNORE INTO scan_items VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"
        };
        let inserted = tx.prepare_cached(insert)?.execute(params![
            id,
            s(&item, "post"),
            s(&item, "video"),
            s(&item, "reel"),
            s(&item, "live"),
            s(&item, "kind"),
            s(&item, "title"),
            s(&item, "description"),
            s(&item, "thumb"),
            n(&item, "published"),
            s(&item, "reason"),
            item["mixed"] == true,
            s(&item, "signature"),
            item["duration"].as_f64(),
            item["views"].as_i64()
        ])?;
        if inserted == 0 {
            counts[1] += 1;
            continue;
        }
        if outside {
            counts[0] += 1;
            continue;
        }
        counts[2] += 1;
        if s(&item, "reason").is_empty() {
            counts[3] += 1
        }
        tx.prepare_cached("INSERT OR IGNORE INTO videos VALUES(?,?,?,?,?)")?
            .execute(params![
                page,
                s(&item, "post"),
                s(&item, "video"),
                s(&item, "reel"),
                s(&item, "live")
            ])?;
    }
    let mut status = "Running";
    let mut error = "";
    let cursor = match graph::next(v) {
        Ok(Some(c)) => {
            if tx.execute("INSERT OR IGNORE INTO cursors VALUES(?,?)", params![id, c])? == 0 {
                status = "Partial";
                error = "[DOTO-SCAN-CURSOR-REPEAT] Meta trả về con trỏ phân trang đã đọc"
            }
            c
        }
        Ok(None) => {
            status = "Completed";
            String::new()
        }
        Err(_) => {
            status = "Partial";
            error = "[DOTO-SCAN-CURSOR-MISSING] Meta chưa trả về con trỏ cho trang tiếp theo";
            String::new()
        }
    };
    tx.execute("UPDATE scan_sessions SET pages_read=pages_read+1,outside=outside+?,duplicates=duplicates+?,found=found+?,eligible=eligible+?,cursor=?,status=?,error=?,finished=CASE WHEN ?!='Running' THEN unixepoch() END,attempts=0,due=0 WHERE id=? AND status='Running'",params![counts[0],counts[1],counts[2],counts[3],cursor,status,error,status,id])?;
    if status != "Running" {
        audit(&tx, status, id)?;
    }
    tx.commit()?;
    Ok(status == "Running")
}
pub async fn run(app: &App, id: i64) -> Result<()> {
    loop {
        let scan = one(&app.db(), "SELECT * FROM scans WHERE id=?", [id])?;
        if !matches!(
            s(&scan, "status"),
            "Running" | "WaitingRateLimit" | "WaitingNetwork"
        ) {
            return Ok(());
        }
        let mut key = ContextKey::new(s(&scan, "page"), "published_posts");
        key.category = "scan";
        let request = graph::RequestDiagnostic::default();
        key.diagnostic = Some(request.clone());
        key.retry = n(&scan, "attempts") > 0;
        let block = quota::blocked(&app.db(), &key)?;
        if block.review || block.active() && !config(&app.db())?.auto_recover {
            app.db().execute("UPDATE scan_sessions SET status='NeedsReview',error='[DOTO-META-RATE] Kiểm tra hạn mức trước khi tiếp tục' WHERE id=? AND status IN ('Running','WaitingRateLimit','WaitingNetwork')",[id])?;
            return Ok(());
        }
        let due = block.until.max(n(&scan, "due"));
        if due > now() {
            if scan["status"] == "Running" {
                app.db().execute("UPDATE scan_sessions SET status='WaitingRateLimit',due=? WHERE id=? AND status='Running'",params![due,id])?;
                app.changed()
            }
            app.wait_until(due).await;
            continue;
        }
        let Ok(t) =
            accounts::page_key(app, s(&scan, "page")).and_then(|k| accounts::token(app, &k))
        else {
            let db = app.db();
            let message = Fault::Token.to_string();
            db.execute(
                "UPDATE scan_sessions SET status='WaitingToken',error=? WHERE id=?",
                params![message, id],
            )?;
            if app.access.is_some() {
                let _ = telemetry::record(&db, "scan", &message, 0);
            }
            return Ok(());
        };
        let mut q = vec![("fields", FIELDS), ("limit", "50")];
        if !s(&scan, "cursor").is_empty() {
            q.push(("after", s(&scan, "cursor")))
        }
        if app.db().execute("UPDATE scan_sessions SET calls=calls+1,status='Running',error='' WHERE id=? AND status IN ('Running','WaitingRateLimit','WaitingNetwork')",[id])?==0{return Ok(())}
        let res = app
            .send(
                &key,
                &t,
                &format!("{}/published_posts", s(&scan, "page_id")),
                &q,
                false,
            )
            .await;
        if matches!(res, Err(Fault::Admin)) {
            app.db().execute(
                "UPDATE scan_sessions SET calls=max(0,calls-1),error=? WHERE id=?",
                params![Fault::Admin.to_string(), id],
            )?;
            app.changed();
            app.wait_until(now() + 5).await;
            continue;
        }
        let more = {
            let mut db = app.db();
            if one(&db, "SELECT status FROM scans WHERE id=?", [id])?["status"] != "Running" {
                return Ok(());
            }
            match res {
                Ok(v) => {
                    let more = store_page(&mut db, &scan, &v)?;
                    if !more && app.access.is_some() {
                        if let Ok(row) = one(
                            &db,
                            "SELECT error FROM scan_sessions WHERE id=? AND status='Partial'",
                            [id],
                        ) {
                            let _ = telemetry::record(&db, "scan", s(&row, "error"), 0);
                        }
                    }
                    more
                }
                Err(f) => {
                    let message = request.format(f, f.message());
                    let a = n(&scan, "attempts") + 1;
                    let retry = f == Fault::Rate
                        || matches!(f, Fault::Temporary | Fault::Network)
                            && a <= config(&db)?.retries;
                    let state = if retry || matches!(f, Fault::Permission | Fault::Token) {
                        f.state()
                    } else {
                        "Partial"
                    };
                    db.execute(
                        "UPDATE scan_sessions SET status=?,error=?,attempts=?,due=? WHERE id=?",
                        params![
                            state,
                            message,
                            a,
                            quota::blocked(&db, &key)?.until.max(now() + backoff(a)),
                            id
                        ],
                    )?;
                    if app.access.is_some() {
                        let _ = telemetry::record(&db, "scan", &message, 0);
                    }
                    retry
                }
            }
        };
        app.changed();
        if !more {
            return Ok(());
        }
        let delay = quota::status(&app.db(), &key, now())?.policy.delay;
        tokio::time::sleep(std::time::Duration::from_millis((delay * 150) as u64)).await
    }
}

fn thumbnail(raw: &str) -> &str {
    if let Ok(u) = url::Url::parse(raw) {
        if u.scheme() == "https"
            && u.host_str()
                .is_some_and(|h| h.ends_with(".fbcdn.net") || h.ends_with(".fbsbx.com"))
            && u.username().is_empty()
            && u.password().is_none()
            && !u
                .query_pairs()
                .any(|(k, _)| k.eq_ignore_ascii_case("access_token"))
        {
            return raw;
        }
    }
    ""
}
