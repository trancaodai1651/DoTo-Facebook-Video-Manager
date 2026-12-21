use crate::*;
use reqwest::{Client, Method};
use std::time::Duration;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Admin,
    Token,
    Permission,
    Rate,
    Network,
    Temporary,
    Unsupported,
    Unknown,
    Storage,
    Interrupted,
}
impl Fault {
    pub fn code(self) -> &'static str {
        match self {
            Self::Admin => "DOTO-ADMIN-WAIT",
            Self::Token => "DOTO-TOKEN",
            Self::Permission => "DOTO-META-PERMISSION",
            Self::Rate => "DOTO-META-RATE",
            Self::Network => "DOTO-META-NETWORK",
            Self::Temporary => "DOTO-META-TEMPORARY",
            Self::Unsupported => "DOTO-META-UNSUPPORTED",
            Self::Unknown => "DOTO-DELETE-UNKNOWN",
            Self::Storage => "DOTO-STORAGE",
            Self::Interrupted => "DOTO-INTERRUPTED",
        }
    }
    pub fn message(self) -> &'static str {
        match self{
 Self::Admin=>"Đang chờ quyền truy cập từ dịch vụ quản trị",
 Self::Interrupted=>"Đã dừng trước khi gửi",Self::Token=>"Token hết hạn, bị thu hồi hoặc chưa kết nối",
 Self::Permission=>"Thiếu quyền hoặc ứng dụng không được cấp truy cập. Kiểm tra pages_show_list, pages_read_engagement, pages_manage_posts",
 Self::Rate=>"Đang chờ hạn mức Meta",Self::Network=>"Không kết nối được Meta",Self::Temporary=>"Meta tạm thời không sẵn sàng",Self::Unsupported=>"Meta không hỗ trợ thao tác, trường dữ liệu hoặc đối tượng này",Self::Unknown=>"Kết quả không rõ. Cần kiểm tra trên Facebook",Self::Storage=>"Không ghi được mức sử dụng API"
 }
    }
    pub fn state(self) -> &'static str {
        match self {
            Self::Token => "WaitingToken",
            Self::Rate => "WaitingRateLimit",
            Self::Network | Self::Temporary => "WaitingNetwork",
            Self::Unknown => "NeedsReview",
            Self::Permission => "PermissionDenied",
            _ => "Failed",
        }
    }
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message())
    }
}
impl std::error::Error for Fault {}

#[derive(Clone, Debug, Default)]
pub struct RequestDiagnostic(Arc<Mutex<Option<(i64, i64, i64)>>>);

impl RequestDiagnostic {
    pub fn format(&self, fault: Fault, message: &str) -> String {
        let details = match *self.0.lock().unwrap() {
            Some((status, code, subcode)) if status > 0 && code > 0 => {
                format!(" (HTTP {status}, Meta {code}/{subcode})")
            }
            Some((status, _, _)) if status > 0 => format!(" (HTTP {status})"),
            _ => String::new(),
        };
        format!("[{0}] {message}{details}", fault.code())
    }
}
pub fn classify(status: u16, body: &Value, write: bool) -> std::result::Result<(), Fault> {
    let code = body["error"]["code"].as_i64().unwrap_or(0);
    if (status >= 500 || status == 408) && write {
        return Err(Fault::Unknown);
    }
    Err(match code {
        190 | 102 => Fault::Token,
        4 | 17 | 32 | 613 | 80000..=80006 | 80008 | 80009 | 80014 => Fault::Rate,
        _ if status == 429 => Fault::Rate,
        10 | 200..=299 => Fault::Permission,
        _ if status == 403 => Fault::Permission,
        _ if status >= 500 || body["error"]["is_transient"] == true => Fault::Temporary,
        _ if status == 408 => Fault::Temporary,
        _ if !body["error"].is_null() || !(200..300).contains(&status) => Fault::Unsupported,
        _ if write && body != true && body["success"] != true => Fault::Unknown,
        _ => return Ok(()),
    })
}
pub struct MetaGraphClient {
    client: Client,
    base: String,
    lock: tokio::sync::Mutex<()>,
}
impl MetaGraphClient {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .timeout(Duration::from_secs(35))
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .build()?,
            base: "https://graph.facebook.com/v27.0".into(),
            lock: tokio::sync::Mutex::new(()),
        })
    }
    #[cfg(test)]
    pub fn mock(base: String) -> Self {
        Self {
            base,
            ..Self::new().unwrap()
        }
    }
}
impl App {
    #[cfg(test)]
    pub async fn request(
        &self,
        t: &str,
        path: &str,
        q: &[(&str, &str)],
        write: bool,
    ) -> Result<Value, Fault> {
        self.send(&ContextKey::new("", "identity"), t, path, q, write)
            .await
    }
    pub async fn send(
        &self,
        k: &ContextKey,
        t: &str,
        path: &str,
        q: &[(&str, &str)],
        write: bool,
    ) -> Result<Value, Fault> {
        let _lock = self.graph.lock.lock().await;
        self.authorize_graph().await?;
        if let Some(diagnostic) = &k.diagnostic {
            *diagnostic.0.lock().unwrap() = None;
        }
        let at = now();
        let queue_page = (k.queue > 0).then(|| format!("{}:{}", k.account, k.page));
        let (block, c) = {
            let db = self.db();
            if let Some(page) = &queue_page {
                if accounts::token_deadline(&db, page)
                    .map_err(|_| Fault::Storage)?
                    .is_some_and(|deadline| deadline <= at)
                {
                    return Err(Fault::Token);
                }
            }
            let block = quota::blocked(&db, k).map_err(|_| Fault::Storage)?;
            if block.active()
                && (k.category == "token_expiry"
                    || block.until > at
                    || (!k.manual && k.category != "connect" && block.review))
            {
                return Err(Fault::Rate);
            }
            if k.manual {
                let last = db
                    .query_row(
                        "SELECT coalesce((SELECT last_probe FROM api_schedule WHERE page=?),0)",
                        [&k.page],
                        |r| r.get::<_, i64>(0),
                    )
                    .map_err(|_| Fault::Storage)?;
                if at - last < 15 {
                    return Ok(json!({"cached":true}));
                }
            }
            (block, config(&db).map_err(|_| Fault::Storage)?)
        };
        if block.active() {
            if !(k.manual || k.category == "connect" || c.auto_recover) {
                return Err(Fault::Rate);
            }
            self.wire(k, t, "me", &[("fields", "id")], false, true)
                .await?;
            if quota::blocked(&self.db(), k)
                .map_err(|_| Fault::Storage)?
                .active()
            {
                return Err(Fault::Rate);
            }
            if k.manual {
                return Ok(json!({"checked":true}));
            }
            self.authorize_graph().await?;
        }
        if write {
            let db = self.db();
            if let Some(page) = &queue_page {
                if accounts::token_deadline(&db, page)
                    .map_err(|_| Fault::Storage)?
                    .is_some_and(|deadline| deadline <= now())
                {
                    return Err(Fault::Token);
                }
            }
            let ok=db.query_row("SELECT EXISTS(SELECT 1 FROM deletion_items i JOIN deletion_queues q ON q.id=i.queue WHERE i.queue=? AND i.post=? AND i.status='Sending' AND q.status='Running')",params![k.queue,path],|r|r.get::<_,bool>(0)).map_err(|_|Fault::Storage)?;
            if !ok {
                return Err(Fault::Interrupted);
            }
        }
        self.wire(k, t, path, q, write, false).await
    }
    async fn wire(
        &self,
        k: &ContextKey,
        token: &str,
        path: &str,
        query: &[(&str, &str)],
        write: bool,
        recovery: bool,
    ) -> Result<Value, Fault> {
        let start = std::time::Instant::now();
        let url = format!("{}/{}", self.graph.base, path);
        let res = self
            .graph
            .client
            .request(if write { Method::DELETE } else { Method::GET }, url)
            .bearer_auth(token)
            .query(query)
            .send()
            .await;
        let mut m = quota::Metric {
            write,
            recovery,
            subrequests: 1,
            ..Default::default()
        };
        let mut result = match res {
            Ok(r) => {
                let status = r.status().as_u16();
                m.status = i64::from(status);
                m.usage = Usage::at(r.headers(), now());
                match r.json::<Value>().await {
                    Ok(mut v) => {
                        m.body(&v);
                        if m.fault == Some(Fault::Rate) {
                            Err(Fault::Rate)
                        } else {
                            classify(status, &v, write).map(|_| {
                                sanitize(&mut v, token);
                                v
                            })
                        }
                    }
                    Err(_) if status == 429 => Err(Fault::Rate),
                    Err(_) if write => Err(Fault::Unknown),
                    Err(_) => Err(Fault::Temporary),
                }
            }
            Err(e) if !write || e.is_connect() => Err(Fault::Network),
            Err(_) => Err(Fault::Unknown),
        };
        let mut ctx = k.clone();
        if (recovery || k.manual)
            && result
                .as_ref()
                .is_ok_and(|v| !numeric(s(v, "id")) || (!k.page.is_empty() && s(v, "id") != k.page))
        {
            result = Err(Fault::Token)
        }
        if path == "me" && ctx.account.is_empty() {
            if let Ok(v) = &result {
                let id = s(v, "id");
                if numeric(id) {
                    ctx.account = if ctx.page.is_empty() {
                        format!("user:{id}")
                    } else {
                        format!("page:{id}")
                    };
                }
            }
        }
        m.elapsed = start.elapsed().as_millis() as i64;
        m.fault = result.as_ref().err().copied();
        if let Some(diagnostic) = &k.diagnostic {
            *diagnostic.0.lock().unwrap() = m.fault.map(|_| (m.status, m.code, m.subcode));
        }
        let notice =
            quota::record(&mut self.db(), &ctx, &self.session, &m, now()).map_err(|_| {
                if write {
                    Fault::Unknown
                } else {
                    Fault::Storage
                }
            })?;
        if let Some(msg) = notice {
            self.alert(msg)
        }
        self.changed();
        result
    }
    pub async fn check_limit(&self, page: &str, force: bool) -> Result<Value> {
        let mut k = ContextKey::new(page, "post");
        let scan_key = ContextKey::new(page, "published_posts");
        if !quota::blocked(&self.db(), &k)?.active()
            && quota::blocked(&self.db(), &scan_key)?.active()
        {
            k = scan_key
        }
        k.manual = true;
        k.category = "check";
        let status = quota::status(&self.db(), &k, now())?;
        let cached = !force
            && ((status.age.is_some_and(|age| age <= rate::TTL)
                && !status.missing
                && status.token == "VALID")
                || status.block.active());
        if !cached {
            let token = accounts::token(self, &accounts::page_key(self, page)?)?;
            let val = self
                .send(&k, &token, "me", &[("fields", "id")], false)
                .await?;
            return Ok(
                json!({"cached":val["cached"]==true,"status":quota::status(&self.db(),&k,now())?}),
            );
        }
        Ok(json!({"cached":true,"status":status}))
    }
}

pub fn next(v: &Value) -> Result<Option<String>> {
    if v["paging"]["next"].is_null() {
        return Ok(None);
    }
    let cursor = v["paging"]["cursors"]["after"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() < 4096 && !s.contains("access_token"))
        .context("Phân trang thiếu cursor an toàn")?;
    Ok(Some(cursor.into()))
}
pub fn numeric(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_digit())
}

fn sanitize(v: &mut Value, secret: &str) {
    match v {
        Value::Object(o) => {
            for (k, child) in o.iter_mut() {
                if k != "access_token" {
                    sanitize(child, secret)
                }
            }
        }
        Value::Array(a) => {
            for child in a {
                sanitize(child, secret)
            }
        }
        Value::String(x) if !secret.is_empty() && x.contains(secret) => {
            *x = x.replace(secret, "[hidden]")
        }
        _ => (),
    }
}
