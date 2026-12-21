use crate::*;
use std::time::Duration;
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    SignedOut,
    Active,
    Offline,
    Suspended,
    Blocked,
}

struct Session {
    username: String,
    token: Zeroizing<String>,
}

pub struct Access {
    endpoint: url::Url,
    client: reqwest::Client,
    device: String,
    state: Mutex<(Status, Option<Session>)>,
    requests: tokio::sync::Mutex<()>,
}

impl Access {
    pub fn new(db: &Connection) -> Result<Self> {
        let endpoint: url::Url = option_env!("DOTO_ADMIN_URL")
            .filter(|url| !url.is_empty())
            .unwrap_or("http://127.0.0.1:14732/")
            .parse()?;
        Self::with_endpoint(db, endpoint)
    }

    pub(crate) fn with_endpoint(db: &Connection, endpoint: url::Url) -> Result<Self> {
        let loopback = endpoint.scheme() == "http" && endpoint.host_str() == Some("127.0.0.1");
        ensure!(
            (loopback || endpoint.scheme() == "https")
                && endpoint.has_host()
                && endpoint.username().is_empty()
                && endpoint.password().is_none()
                && endpoint.query().is_none()
                && endpoint.fragment().is_none()
                && endpoint.path() == "/",
            "[DOTO-ADMIN-CONFIG] Địa chỉ dịch vụ quản trị không hợp lệ."
        );
        db.execute(
            "INSERT OR IGNORE INTO installation VALUES(1,?)",
            [uuid::Uuid::new_v4().to_string()],
        )?;
        let device = db.query_row("SELECT device FROM installation WHERE id=1", [], |r| {
            r.get(0)
        })?;
        Ok(Self {
            endpoint,
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(4))
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .build()?,
            device,
            state: Mutex::new((Status::SignedOut, None)),
            requests: tokio::sync::Mutex::new(()),
        })
    }

    pub fn summary(&self) -> Value {
        let state = self.state.lock().unwrap();
        json!({"status":state.0,"username":state.1.as_ref().map(|s| s.username.as_str())})
    }

    pub fn active(&self) -> bool {
        self.state.lock().unwrap().0 == Status::Active
    }

    pub async fn login(&self, username: &str, password: &str) -> Result<()> {
        ensure!(
            (3..=64).contains(&username.len()) && (1..=256).contains(&password.len()),
            "[DOTO-ADMIN-LOGIN] Kiểm tra tên đăng nhập và mật khẩu."
        );
        let _request = self.requests.lock().await;
        ensure!(
            !self.active(),
            "[DOTO-ADMIN-SESSION] Hãy đăng xuất trước khi đổi tài khoản."
        );
        let response = self
            .client
            .post(self.endpoint.join("v1/login")?)
            .json(
                &json!({"username": username, "password": password, "device": self.device,
                "platform": std::env::consts::OS, "version": env!("CARGO_PKG_VERSION")}),
            )
            .send()
            .await
            .map_err(|_| anyhow!("[DOTO-ADMIN-OFFLINE] Không kết nối được dịch vụ quản trị."))?;
        match response.status().as_u16() {
            200 => (),
            401 => bail!("[DOTO-ADMIN-LOGIN] Tên đăng nhập hoặc mật khẩu không đúng."),
            403 => bail!("[DOTO-ADMIN-RESTRICTED] Tài khoản đang bị đình chỉ hoặc chặn."),
            429 => bail!("[DOTO-ADMIN-RATE] Đã thử đăng nhập nhiều lần. Hãy thử lại sau."),
            _ => bail!("[DOTO-ADMIN-OFFLINE] Dịch vụ quản trị chưa sẵn sàng."),
        }
        let mut reply = response
            .json::<Value>()
            .await
            .map_err(|_| anyhow!("[DOTO-ADMIN-RESPONSE] Phản hồi đăng nhập không hợp lệ."))?;
        let token = match reply["token"].take() {
            Value::String(token) if token.len() == 43 => Zeroizing::new(token),
            _ => bail!("[DOTO-ADMIN-RESPONSE] Phiên đăng nhập không hợp lệ."),
        };
        *self.state.lock().unwrap() = (
            Status::Active,
            Some(Session {
                username: username.into(),
                token,
            }),
        );
        Ok(())
    }

    pub async fn refresh(&self) -> bool {
        let _request = self.requests.lock().await;
        let token = self
            .state
            .lock()
            .unwrap()
            .1
            .as_ref()
            .map(|s| s.token.clone());
        let Some(token) = token else {
            return false;
        };
        let response = self
            .client
            .post(self.endpoint.join("v1/heartbeat").unwrap())
            .bearer_auth(token.as_str())
            .send()
            .await;
        let status = match response.map(|r| r.status().as_u16()) {
            Ok(204) => Status::Active,
            Ok(401) => Status::SignedOut,
            Ok(403) => Status::Blocked,
            Ok(423) => Status::Suspended,
            _ => Status::Offline,
        };
        let mut state = self.state.lock().unwrap();
        state.0 = status;
        if status == Status::SignedOut {
            state.1 = None;
        }
        status == Status::Active
    }

    pub async fn logout(&self) {
        let _request = self.requests.lock().await;
        let session = {
            let mut state = self.state.lock().unwrap();
            state.0 = Status::SignedOut;
            state.1.take()
        };
        if let Some(session) = session {
            let _ = self
                .client
                .post(self.endpoint.join("v1/logout").unwrap())
                .bearer_auth(session.token.as_str())
                .send()
                .await;
        }
    }

    pub async fn report(&self, payload: &Value) -> bool {
        let token = {
            let state = self.state.lock().unwrap();
            if state.0 != Status::Active {
                return false;
            }
            state.1.as_ref().map(|s| s.token.clone())
        };
        let Some(token) = token else {
            return false;
        };
        self.client
            .post(self.endpoint.join("v1/report").unwrap())
            .bearer_auth(token.as_str())
            .json(payload)
            .send()
            .await
            .is_ok_and(|response| response.status().as_u16() == 204)
    }
}

impl App {
    pub async fn authorize_graph(&self) -> Result<(), Fault> {
        if let Some(access) = &self.access {
            let before = access.summary()["status"].clone();
            let allowed = access.refresh().await;
            if before != access.summary()["status"] {
                self.changed();
            }
            if !allowed {
                return Err(Fault::Admin);
            }
        }
        Ok(())
    }
}
