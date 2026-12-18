use crate::*;
use reqwest::header::HeaderMap;
pub const TTL: i64 = 120;
pub const APP: &str = "app:*";
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub limit: i64,
    pub buffer: i64,
    pub delay: i64,
    pub rest: i64,
    pub retries: i64,
    pub thresholds: [i64; 4],
    pub theme: String,
    pub notify: bool,
    pub mode: String,
    pub resume: i64,
    pub cooldown: i64,
    pub auto_recover: bool,
    pub retention: i64,
    pub tiers: [[i64; 3]; 4],
    pub recovery_limit: i64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            limit: 50,
            buffer: 1,
            delay: 3,
            rest: 60,
            retries: 5,
            thresholds: [50, 70, 80, 85],
            theme: "system".into(),
            notify: true,
            mode: "automatic".into(),
            resume: 75,
            cooldown: 300,
            auto_recover: true,
            retention: 90,
            recovery_limit: 5,
            tiers: [[5, 30, 120], [10, 15, 300], [20, 5, 600], [10, 10, 180]],
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Policy {
    pub level: i64,
    pub delay: i64,
    pub cap: i64,
    pub rest: i64,
    pub label: &'static str,
}
impl Config {
    pub fn size(&self) -> Result<i64> {
        ensure!(
            (1..=10000).contains(&self.limit)
                && (0..self.limit).contains(&self.buffer)
                && (1..=3600).contains(&self.delay)
                && (0..=86400).contains(&self.rest)
                && (0..=10).contains(&self.retries)
                && self.thresholds[0] > 0
                && self.thresholds[3] <= 100
                && self.thresholds.windows(2).all(|a| a[0] < a[1])
                && matches!(self.theme.as_str(), "light" | "dark" | "system")
                && matches!(self.mode.as_str(), "automatic" | "conservative" | "custom")
                && (1..self.thresholds[3]).contains(&self.resume)
                && (30..=86400).contains(&self.cooldown)
                && (1..=10).contains(&self.recovery_limit)
                && (1..=730).contains(&self.retention)
                && self.tiers.iter().all(|t| (1..=3600).contains(&t[0])
                    && (1..=10000).contains(&t[1])
                    && (0..=86400).contains(&t[2])),
            "Kiểm tra ngưỡng tăng dần, ngưỡng phục hồi và cấu hình nhóm"
        );
        Ok(self.limit - self.buffer)
    }
    pub fn level(&self, peak: Option<i64>) -> i64 {
        peak.map_or(-1, |p| {
            self.thresholds.iter().filter(|t| p >= **t).count() as i64
        })
    }
    pub fn policy(&self, level: i64, ramp: i64) -> Policy {
        let custom = self.mode == "custom";
        let tiers = if custom {
            self.tiers
        } else {
            Self::default().tiers
        };
        let mut v = [self.delay, self.limit - self.buffer, self.rest];
        let mut restrict = |t: [i64; 3]| v = [v[0].max(t[0]), v[1].min(t[1]), v[2].max(t[2])];
        if level < 0 || self.mode == "conservative" {
            restrict(tiers[3]);
        }
        for t in tiers.iter().take(level.max(ramp).clamp(0, 3) as usize) {
            restrict(*t)
        }
        Policy {
            level,
            delay: v[0],
            cap: if level >= 4 { 0 } else { v[1] },
            rest: v[2],
            label: match level {
                0 => "Bình thường",
                1 => "Đang điều tiết",
                2 => "Cảnh báo",
                3 => "Hạn chế",
                4 => "Tạm dừng tự động",
                _ => "Chưa xác định",
            },
        }
    }
    #[cfg(test)]
    pub fn pace(&self, peak: Option<i64>) -> i64 {
        self.policy(self.level(peak), 0).delay
    }
}
#[derive(Default, Serialize, Clone, Debug)]
pub struct Sample {
    pub source: String,
    pub object: String,
    pub buc: String,
    pub calls: Option<i64>,
    pub cpu: Option<i64>,
    pub wall: Option<i64>,
    pub minutes: Option<i64>,
}
impl Sample {
    pub fn peak(&self) -> Option<i64> {
        [self.calls, self.cpu, self.wall]
            .into_iter()
            .flatten()
            .max()
    }
    pub fn relevant(&self) -> bool {
        self.buc.is_empty() || self.buc == "pages"
    }
    pub fn scope(&self, page: &str) -> String {
        match self.source.as_str() {
            "x-page-usage" if !page.is_empty() => format!("page:{page}"),
            "x-business-use-case-usage" if !self.object.is_empty() => {
                format!("buc:{}:{}", self.object, self.buc)
            }
            _ => APP.into(),
        }
    }
}
#[derive(Default, Debug)]
pub struct Usage {
    pub peak: Option<i64>,
    pub wait: i64,
    pub retry: i64,
    pub samples: Vec<Sample>,
}
fn metric(v: &Value, k: &str) -> Option<i64> {
    v[k].as_f64()
        .filter(|x| x.is_finite() && *x >= 0.0)
        .map(|x| (x.ceil() as i64).min(i64::MAX / 120))
}
impl Usage {
    fn push(&mut self, source: &str, obj: &str, v: &Value) {
        let buc = s(v, "type");
        if !v.is_object()
            || buc.len() > 48
            || !buc.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return;
        }
        let a = Sample {
            source: source.into(),
            object: obj.into(),
            buc: buc.to_ascii_lowercase(),
            calls: metric(v, "call_count"),
            cpu: metric(v, "total_cputime"),
            wall: metric(v, "total_time"),
            minutes: metric(v, "estimated_time_to_regain_access"),
        };
        if a.peak().is_none() && a.minutes.is_none() {
            return;
        }
        if a.relevant() {
            self.peak = self.peak.max(a.peak());
            self.wait = self.wait.max(a.minutes.unwrap_or(0) * 60)
        }
        self.samples.push(a)
    }
    #[cfg(test)]
    pub fn parse(h: &HeaderMap, _: &Config) -> Self {
        Self::at(h, now())
    }
    pub fn at(h: &HeaderMap, at: i64) -> Self {
        let mut u = Self::default();
        for key in ["x-app-usage", "x-page-usage", "x-business-use-case-usage"] {
            for raw in h.get_all(key) {
                let Ok(v) = serde_json::from_slice::<Value>(raw.as_bytes()) else {
                    continue;
                };
                if key == "x-business-use-case-usage" {
                    if let Some(obj) = v.as_object() {
                        for (id, values) in obj {
                            if numeric(id) {
                                if let Some(list) = values.as_array() {
                                    for item in list {
                                        u.push(key, id, item)
                                    }
                                }
                            }
                        }
                    }
                } else {
                    u.push(key, "", &v)
                }
            }
        }
        for v in h.get_all("retry-after") {
            if let Ok(s) = v.to_str() {
                let seconds = s
                    .trim()
                    .parse::<i64>()
                    .ok()
                    .or_else(|| {
                        httpdate::parse_http_date(s.trim())
                            .ok()?
                            .duration_since(std::time::UNIX_EPOCH)
                            .ok()
                            .map(|d| d.as_secs() as i64 - at)
                    })
                    .unwrap_or(0);
                u.retry = u.retry.max(seconds.clamp(0, i64::MAX / 2))
            }
        }
        u.wait = u.wait.max(u.retry);
        u
    }
}
pub fn backoff(n: i64) -> i64 {
    2_i64.pow(n.clamp(1, 10) as u32) + rand::random::<u8>() as i64 % 4
}
pub fn recovery_delay(attempt: i64, c: &Config, mandatory: i64, jitter: i64) -> i64 {
    let base = if mandatory > 0 {
        c.cooldown.max(mandatory)
    } else {
        c.cooldown
            .max([300, 600, 1200, 2400, 3600][attempt.clamp(0, 4) as usize])
    };
    base.max(backoff(attempt)).saturating_add(jitter.max(1))
}
#[cfg(test)]
pub fn gate(db: &Connection) -> Result<i64> {
    Ok(db.query_row(
        "SELECT coalesce(max(until),0) FROM api_cooldowns",
        [],
        |r| r.get(0),
    )?)
}
