use crate::*;
use std::collections::HashSet;
use zeroize::Zeroizing;
type Secret = Zeroizing<String>;
const SERVICE: &str = "vn.doto.facebookvideomanager";
fn credential(key: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, key)
        .map_err(|_| anyhow!("Không mở được kho thông tin xác thực của hệ điều hành"))
}
fn erase(key: &str) -> Result<()> {
    match credential(key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        _ => bail!("Không thể xóa Token khỏi kho thông tin xác thực"),
    }
}
pub fn token(app: &App, key: &str) -> Result<Secret, Fault> {
    if let Some(s) = app.memory.lock().unwrap().get(key) {
        return Ok(s.clone());
    }
    credential(key)
        .ok()
        .and_then(|e| e.get_password().ok())
        .map(Zeroizing::new)
        .ok_or(Fault::Token)
}
pub fn page_key(app: &App, page: &str) -> Result<String, Fault> {
    app.db()
        .query_row(
            "SELECT credential FROM pages WHERE ref=? AND available=1",
            [page],
            |r| r.get(0),
        )
        .map_err(|_| Fault::Token)
}

/// Earliest known cutoff for the current Page Token, or no confirmed cutoff.
pub fn token_deadline(db: &Connection, page: &str) -> Result<Option<i64>> {
    Ok(db.query_row(
        "SELECT (SELECT CASE
            WHEN valid=0 THEN 0
            WHEN expires>0 AND data_expires>0 THEN min(expires,data_expires)
            WHEN expires>0 THEN expires
            WHEN data_expires>0 THEN data_expires
            END FROM token_expiry WHERE token_expiry.page=?1)",
        [page],
        |row| row.get(0),
    )?)
}

impl App {
    async fn read_token_identity(
        &self,
        reference: &str,
        secret: &str,
        connecting: bool,
    ) -> Result<Value> {
        let mut key = ContextKey::new(reference, "identity");
        if connecting {
            key.category = "connect";
        }
        let diagnostic = graph::RequestDiagnostic::default();
        key.diagnostic = Some(diagnostic.clone());
        self.send(&key, secret, "me", &[("fields", "id,name")], false)
            .await
            .map_err(|fault| {
                let hint = if reference.is_empty() {
                    "Kiểm tra lại User Access Token."
                } else {
                    "Chọn Page Access Token của đúng Fanpage trong Graph API Explorer."
                };
                anyhow!(diagnostic.format(
                    fault,
                    &format!("Meta không xác minh được danh tính token. {hint}")
                ))
            })
    }

    async fn check_page_read_access(
        &self,
        reference: &str,
        page: &str,
        secret: &str,
    ) -> Result<()> {
        let mut key = ContextKey::new(reference, "published_posts");
        let diagnostic = graph::RequestDiagnostic::default();
        key.diagnostic = Some(diagnostic.clone());
        let result = self
            .send(
                &key,
                secret,
                &format!("{page}/published_posts"),
                &[("fields", "id"), ("limit", "1")],
                false,
            )
            .await
            .map_err(|fault| {
                anyhow!(diagnostic.format(
                    fault,
                    &format!("Không đọc được bài đăng của Fanpage. {}", fault.message())
                ))
            })?;
        ensure!(
            result["data"].is_array(),
            "[DOTO-PAGE-READ] Meta chưa trả về danh sách bài đăng của Fanpage."
        );
        Ok(())
    }
}
impl App {
    pub async fn connect(&self, mut arg: Value) -> Result<Value> {
        let secret = Zeroizing::new(
            arg["token"]
                .take()
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string(),
        );
        ensure!(
            !secret.is_empty() && secret.len() <= 4096 && !secret.chars().any(char::is_whitespace),
            "Token không hợp lệ"
        );
        let kind = s(&arg, "kind");
        let save = arg["save"] == true;
        ensure!(matches!(kind, "user" | "page"), "Chọn loại token");
        let reference = if kind == "page" {
            ensure!(numeric(s(&arg, "page")), "Page ID không hợp lệ");
            format!("page:{0}:{0}", s(&arg, "page"))
        } else {
            String::new()
        };
        let me = self.read_token_identity(&reference, &secret, true).await?;
        let id = s(&me, "id");
        ensure!(numeric(id), "ID không hợp lệ");
        if kind == "page" {
            ensure!(id == s(&arg, "page"), "[DOTO-TOKEN-PAGE-MISMATCH] Hãy dùng Page Access Token của đúng Page ID đã chọn. Token của tài khoản cá nhân hoặc Fanpage khác không khớp.");
        }
        let account = format!("{kind}:{id}");
        ensure!(
            s(&arg, "replace").is_empty() || s(&arg, "replace") == account,
            "[DOTO-TOKEN-ACCOUNT-MISMATCH] Token thuộc tài khoản khác."
        );
        let mut permissions = "Page Token · kiểm tra quyền theo thao tác".to_string();
        let mut pages = Vec::new();
        if kind == "page" {
            self.check_page_read_access(&reference, id, &secret).await?;
            pages.push((id.to_string(), s(&me, "name").to_string(), secret.clone()));
        } else {
            let scopes = self
                .send(
                    &ContextKey::new(&account, "permissions"),
                    &secret,
                    "me/permissions",
                    &[],
                    false,
                )
                .await?;
            permissions = scopes["data"]
                .as_array()
                .context("Không đọc được quyền")?
                .iter()
                .filter(|v| v["status"] == "granted")
                .map(|v| s(v, "permission"))
                .collect::<Vec<_>>()
                .join(", ");
            ensure!(
                permissions.split(", ").any(|v| v == "pages_show_list"),
                "Thiếu pages_show_list"
            );
            let mut after = String::new();
            let mut seen = HashSet::new();
            loop {
                let mut q = vec![("fields", "id,name,access_token"), ("limit", "100")];
                if !after.is_empty() {
                    q.push(("after", &after))
                }
                let v = self
                    .send(
                        &ContextKey::new(&account, "accounts"),
                        &secret,
                        "me/accounts",
                        &q,
                        false,
                    )
                    .await?;
                for page in v["data"].as_array().context("Không đọc được Fanpage")? {
                    if numeric(s(page, "id")) && !s(page, "access_token").is_empty() {
                        pages.push((
                            s(page, "id").to_string(),
                            s(page, "name").to_string(),
                            Zeroizing::new(s(page, "access_token").to_string()),
                        ));
                    }
                }
                if let Some(c) = graph::next(&v)? {
                    ensure!(seen.insert(c.clone()), "Cursor lặp");
                    after = c
                } else {
                    break;
                }
            }
        }
        ensure!(
            !self.busy.load(Ordering::SeqCst),
            "Tạm dừng tác vụ trước khi thay Token"
        );
        let old = self.old_keys(&account)?;
        let unchanged: HashSet<String> = {
            let old_pages = rows(
                &self.db(),
                "SELECT id,credential FROM pages WHERE account=? AND available=1",
                [&account],
            )?;
            pages
                .iter()
                .filter_map(|(id, _, candidate)| {
                    let previous = old_pages.iter().find(|p| p["id"] == *id)?;
                    let previous = token(self, s(previous, "credential")).ok()?;
                    (previous.as_str() == candidate.as_str()).then(|| id.clone())
                })
                .collect()
        };
        let revision = uuid::Uuid::new_v4().to_string();
        let mut written = Vec::new();
        let result = (|| -> Result<usize> {
            let mut db = self.db();
            let tx = db.transaction()?;
            tx.execute("INSERT OR REPLACE INTO accounts(id,name,kind,permissions,revision,saved,checked) VALUES(?,?,?,?,?,?,unixepoch())",params![account,s(&me,"name"),kind,permissions,revision,save])?;
            tx.execute("UPDATE pages SET available=0 WHERE account=?", [&account])?;
            tx.execute("DELETE FROM deletion_jobs WHERE confirmed IS NULL", [])?;
            let mut resumed = 0;
            for (pid, name, t) in &pages {
                let page_ref = format!("{account}:{pid}");
                let key = format!("{revision}-{pid}");
                if save {
                    credential(&key)?.set_password(t).map_err(|_| {
                        anyhow!("Không lưu được Token. Thử chế độ chỉ dùng trong phiên.")
                    })?
                } else {
                    self.memory.lock().unwrap().insert(key.clone(), t.clone());
                }
                written.push(key.clone());
                tx.execute("INSERT INTO pages VALUES(?,?,?,?,?,1) ON CONFLICT(ref) DO UPDATE SET name=excluded.name,credential=excluded.credential,available=1",params![page_ref,pid,name,account,key])?;
                if !unchanged.contains(pid) {
                    tx.execute("DELETE FROM token_expiry WHERE page=?", [&page_ref])?;
                    resumed += queue::resume_with_token(&tx, &page_ref)?;
                }
            }
            audit(&tx, "Kết nối", &account)?;
            tx.commit()?;
            Ok(resumed)
        })();
        let resumed = match result {
            Ok(resumed) => resumed,
            Err(e) => {
                self.remove_keys(written, save)?;
                return Err(e);
            }
        };
        // Saving the replacement already committed. A cleanup failure must not
        // leave resumed queues stranded without a worker.
        if self.remove_keys(old.0, old.1).is_err() {
            tracing::warn!("Could not remove a previous credential");
        }
        let page = (kind == "page").then_some(reference);
        Ok(
            json!({"pages":pages.len(),"permissions":permissions,"page":page,"resumed_queues":resumed}),
        )
    }
    fn old_keys(&self, account: &str) -> Result<(Vec<String>, bool)> {
        let db = self.db();
        let keys=rows(&db,"SELECT p.credential,a.saved FROM pages p JOIN accounts a ON p.account=a.id WHERE p.account=? AND p.available=1",[account])?;
        Ok((
            keys.iter()
                .map(|v| s(v, "credential").to_string())
                .collect(),
            keys.first().is_some_and(|v| v["saved"] == 1),
        ))
    }
    fn remove_keys(&self, keys: Vec<String>, stored: bool) -> Result<()> {
        for key in keys {
            self.memory.lock().unwrap().remove(&key);
            if stored {
                erase(&key)?
            }
        }
        Ok(())
    }
    pub fn forget(&self, id: &str) -> Result<()> {
        let old = self.old_keys(id)?;
        self.remove_keys(old.0, old.1)?;
        let mut db = self.db();
        let tx = db.transaction()?;
        tx.execute("UPDATE pages SET available=0 WHERE account=?", [id])?;
        tx.execute(
            "DELETE FROM token_expiry WHERE page IN (SELECT ref FROM pages WHERE account=?)",
            [id],
        )?;
        tx.execute("UPDATE accounts SET saved=0,revision='' WHERE id=?", [id])?;
        tx.execute("DELETE FROM deletion_jobs WHERE confirmed IS NULL", [])?;
        audit(&tx, "Gỡ Token", id)?;
        tx.commit()?;
        Ok(())
    }
    pub async fn inspect_expiry(&self, mut arg: Value) -> Result<Value> {
        let debug_token = Zeroizing::new(match arg["debugger"].take() {
            Value::String(secret) => secret,
            _ => String::new(),
        });
        let authorization = debug_token.trim();
        ensure!(
            !authorization.is_empty()
                && authorization.len() <= 4096
                && !authorization.chars().any(char::is_whitespace),
            "Token xác minh không hợp lệ"
        );
        let page = s(&arg, "page");
        let key = page_key(self, page)?;
        let page_token = token(self, &key)?;
        let mut context = ContextKey::new(page, "debug_token");
        context.category = "token_expiry";
        let response = self
            .send(
                &context,
                authorization,
                "debug_token",
                &[("input_token", &page_token)],
                false,
            )
            .await?;
        let data = &response["data"];
        let valid = data["is_valid"]
            .as_bool()
            .context("Meta chưa trả trạng thái Token")?;
        let expires = data["expires_at"].as_i64().filter(|&at| at >= 0);
        let data_expires = data["data_access_expires_at"].as_i64().filter(|&at| at > 0);
        let db = self.db();
        let changed = db.execute(
            "INSERT OR REPLACE INTO token_expiry(page,expires,data_expires,valid,checked)
             SELECT ref,?,?,?,unixepoch() FROM pages WHERE ref=? AND credential=? AND available=1",
            params![expires, data_expires, valid, page, key],
        )?;
        ensure!(changed == 1, "Token đã thay đổi. Hãy kiểm tra lại.");
        drop(db);
        self.changed();
        Ok(Value::Null)
    }
    pub async fn verify(&self, page: &str) -> Result<Value> {
        let key = page_key(self, page)?;
        let t = token(self, &key)?;
        let me = self.read_token_identity(page, &t, false).await?;
        ensure!(
            page.split(':').next_back() == Some(s(&me, "id")),
            "[DOTO-TOKEN-PAGE-MISMATCH] Token không khớp Page ID của Fanpage."
        );
        self.check_page_read_access(page, s(&me, "id"), &t).await?;
        Ok(json!({"name":me["name"]}))
    }
}
