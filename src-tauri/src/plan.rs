use crate::*;
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Filter {
    pub scan: i64,
    pub outside: bool,
    pub query: String,
    pub kind: String,
    pub eligible: bool,
    pub sort: String,
    pub asc: bool,
    pub selected: Vec<String>,
    pub only: bool,
    pub offset: i64,
    pub partial: bool,
}
pub fn available() -> &'static str {
    "(reason='' OR reason='Ngoài khoảng ngày đã chọn') AND NOT EXISTS(SELECT 1 FROM deletion_items d WHERE d.post=i.post AND d.status NOT IN ('Cancelled','Failed','Skipped','Draft'))"
}
pub fn scan_table(outside: bool) -> &'static str {
    if outside {
        "scan_outside"
    } else {
        "scan_items"
    }
}
impl Filter {
    pub fn clause(&self) -> String {
        let sort = match self.sort.as_str() {
            "title" => "title",
            "post" => "post",
            "kind" => "kind",
            _ => "published",
        };
        let dir = if self.asc { "ASC" } else { "DESC" };
        let table = scan_table(self.outside);
        format!("FROM {table} i WHERE scan=?1 AND (?2='' OR instr(lower(title||' '||description||' '||post||' '||video||reel||live),lower(?2))>0) AND (?3='' OR kind=?3) AND (?4=0 OR ({})) AND (?5=0 OR post IN (SELECT value FROM json_each(?6))) ORDER BY {sort} {dir},post",available())
    }
    pub fn args(&self) -> [rusqlite::types::Value; 6] {
        [
            self.scan.into(),
            self.query.clone().into(),
            self.kind.clone().into(),
            self.eligible.into(),
            self.only.into(),
            json!(self.selected).to_string().into(),
        ]
    }
    pub fn list(&self, db: &Connection, mode: &str) -> Result<Value> {
        let clause = self.clause();
        let allowed = available();
        let offset = self.offset.max(0);
        if mode == "ids" {
            let data = rows(
                db,
                &format!("SELECT post FROM (SELECT post,({allowed}) ok {clause}) WHERE ok"),
                self.args(),
            )?;
            return Ok(json!(data.iter().map(|v| s(v, "post")).collect::<Vec<_>>()));
        }
        let summary=one(db,&format!("SELECT count(*) total,coalesce(sum(ok),0) eligible,coalesce(sum(marked),0) visible FROM (SELECT ({allowed}) ok,post IN (SELECT value FROM json_each(?6)) marked {clause})"),self.args())?;
        Ok(
            json!({"summary":summary,"items":rows(db,&format!("SELECT post,video,reel,live,title,description,published,kind,reason,thumb,duration,views,({allowed}) ok {clause} LIMIT 250 OFFSET {offset}"),self.args())?}),
        )
    }
}
pub fn split(count: usize, size: usize) -> Vec<usize> {
    (0..count)
        .step_by(size)
        .map(|i| (count - i).min(size))
        .collect()
}
pub fn prepare(db: &mut Connection, mut f: Filter) -> Result<Value> {
    let tx = db.transaction()?;
    tx.execute("DELETE FROM deletion_jobs WHERE confirmed IS NULL", [])?;
    let scan=one(&tx,"SELECT s.*,a.revision,a.permissions,a.kind,p.available FROM scans s JOIN accounts a ON s.account=a.id JOIN pages p ON s.page=p.ref WHERE s.id=?",[f.scan])?;
    ensure!(scan["available"] == 1, "Kết nối lại Fanpage");
    ensure!(
        scan["kind"] != "user"
            || s(&scan, "permissions")
                .split(", ")
                .any(|p| p == "pages_manage_posts"),
        "Thiếu pages_manage_posts"
    );
    ensure!(
        !matches!(
            s(&scan, "status"),
            "Running" | "WaitingRateLimit" | "WaitingNetwork"
        ),
        "Hãy tạm dừng hoặc hoàn tất quét"
    );
    let key = ContextKey::new(s(&scan, "page"), "post");
    ensure!(
        !quota::blocked(&tx, &key)?.active(),
        "Đang chờ phục hồi hạn mức. Chưa tạo kế hoạch xóa."
    );
    let partial = scan["status"] != "Completed";
    ensure!(!partial || f.partial, "Phải xác nhận dữ liệu một phần");
    let selected = !f.selected.is_empty();
    let original = json!({"query":f.query,"kind":f.kind,"eligible":f.eligible,"sort":f.sort,"asc":f.asc,"only":f.only,"outside":f.outside});
    if selected {
        f.query.clear();
        f.kind.clear();
        f.only = true
    }
    f.eligible = true;
    let ids = rows(&tx, &format!("SELECT post {} ", f.clause()), f.args())?;
    ensure!(!ids.is_empty(), "Không có bài đủ điều kiện");
    ensure!(
        !selected || ids.len() == f.selected.len(),
        "Mục đã chọn thay đổi hoặc có ID trùng. Hãy kiểm tra lại"
    );
    let size = config(&tx)?.size()? as usize;
    let sizes = split(ids.len(), size);
    tx.execute("INSERT INTO deletion_jobs(scan,revision,page_id,page_name,filters,partial,selected,size,total,outside) VALUES(?,?,?,?,?,?,?,?,?,?)",params![f.scan,s(&scan,"revision"),s(&scan,"page_id"),s(&scan,"name"),original.to_string(),partial,selected,size,ids.len(),f.outside])?;
    let job = tx.last_insert_rowid();
    for (index, chunk) in ids.chunks(size).enumerate() {
        tx.execute(
            "INSERT INTO deletion_queues(job,position) VALUES(?,?)",
            params![job, index + 1],
        )?;
        let q = tx.last_insert_rowid();
        let mut stmt = tx.prepare_cached("INSERT INTO deletion_items(queue,post) VALUES(?,?)")?;
        for row in chunk {
            let post = s(row, "post");
            ensure!(
                scanner::valid_post(post, s(&scan, "page_id")),
                "Sai Fanpage"
            );
            stmt.execute(params![q, post])?;
        }
    }
    tx.commit()?;
    Ok(
        json!({"job":job,"total":ids.len(),"sizes":sizes,"name":scan["name"],"page":scan["page_id"],"scan":f.scan,"created":scan["created"],"start":scan["start"],"end":scan["end"],"filters":original,"partial":partial,"selected":selected}),
    )
}
pub fn confirm(db: &mut Connection, arg: &Value) -> Result<()> {
    let tx = db.transaction()?;
    let job = n(arg, "job");
    let j=one(&tx,"SELECT j.*,s.page,s.status,a.revision actual,p.available FROM deletion_jobs j JOIN scans s ON j.scan=s.id JOIN accounts a ON a.id=s.account JOIN pages p ON p.ref=s.page WHERE j.id=? AND j.confirmed IS NULL",[job])?;
    ensure!(
        !quota::blocked(&tx, &ContextKey::new(s(&j, "page"), "post"))?.active()
            && j["revision"] == j["actual"]
            && j["available"] == 1
            && j["page_id"] == arg["page"]
            && j["scan"] == arg["scan"]
            && j["total"] == arg["total"],
        "Kế hoạch đã thay đổi"
    );
    ensure!(arg["post"] == true, "Chưa xác nhận xóa bài viết");
    tx.execute(
        "UPDATE deletion_jobs SET confirmed=unixepoch() WHERE id=?",
        [job],
    )?;
    tx.execute(
        "UPDATE deletion_queues SET status='Pending' WHERE job=?",
        [job],
    )?;
    tx.execute("UPDATE deletion_items SET status='Pending',accept_changed=? WHERE queue IN (SELECT id FROM deletion_queues WHERE job=?)",params![arg["acceptChanged"] == true,job])?;
    audit(&tx, "Xác nhận xóa bài viết", job)?;
    tx.commit()?;
    Ok(())
}
pub fn detail(db: &Connection, arg: &Value) -> Result<Vec<Value>> {
    let offset = n(arg, "offset").max(0);
    rows(db,"SELECT q.position,i.post,t.title,t.video,t.live,t.reel,t.kind,i.status,i.error,i.attempts,i.updated,
        (q.status='CompletedWithErrors' AND i.status='Skipped' AND i.error LIKE '[DOTO-POST-CHANGED] %') can_retry_changed
        FROM deletion_items i JOIN deletion_queues q ON q.id=i.queue JOIN deletion_jobs j ON j.id=q.job
        JOIN deletion_snapshots t ON t.scan=j.scan AND t.post=i.post AND t.outside=j.outside
        WHERE (q.id=? OR q.job=?) ORDER BY q.position,i.rowid LIMIT 100 OFFSET ?",params![n(arg,"queue"),n(arg,"job"),offset])
}
