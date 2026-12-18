use crate::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    version: u32,
    pages: Vec<Channel>,
    #[serde(default)]
    settings: Option<Config>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Channel {
    id: String,
    name: String,
    owner_id: String,
    owner_name: String,
    kind: String,
}

pub fn download(db: &Connection) -> Result<Value> {
    Ok(json!({"version":1,"settings":config(db)?,"pages":rows(db,
        "SELECT p.id,p.name,a.id owner_id,a.name owner_name,a.kind
         FROM pages p JOIN accounts a ON a.id=p.account ORDER BY p.name,p.ref", [])?}))
}

pub fn load(db: &mut Connection, value: Value) -> Result<Value> {
    let profile: Profile = serde_json::from_value(value).context("Hồ sơ DoTo không hợp lệ")?;
    ensure!(
        profile.version == 1 && profile.pages.len() <= 10_000,
        "Phiên bản hoặc số kênh không hợp lệ"
    );
    let tx = db.transaction()?;
    if let Some(settings) = profile.settings {
        settings.size()?;
        tx.execute(
            "UPDATE settings SET value=?",
            [serde_json::to_string(&settings)?],
        )?;
        quota::apply_threshold(&tx, &settings, now())?;
    }
    let mut imported = 0;
    for channel in profile.pages {
        let (kind, owner) = channel
            .owner_id
            .split_once(':')
            .context("Tài khoản trong hồ sơ không hợp lệ")?;
        ensure!(
            numeric(&channel.id)
                && numeric(owner)
                && kind == channel.kind
                && matches!(kind, "user" | "page")
                && (kind != "page" || owner == channel.id)
                && channel.name.len() <= 4096
                && channel.owner_name.len() <= 4096,
            "Thông tin kênh không hợp lệ"
        );
        tx.execute(
            "INSERT OR IGNORE INTO accounts(id,name,kind,permissions,revision,saved) VALUES(?,?,?,'','',0)",
            params![channel.owner_id,channel.owner_name,kind],
        )?;
        imported += tx.execute(
            "INSERT OR IGNORE INTO pages(ref,id,name,account,credential,available) VALUES(?,?,?,?,'',0)",
            params![format!("{}:{}",channel.owner_id,channel.id),channel.id,channel.name,channel.owner_id],
        )?;
    }
    tx.commit()?;
    Ok(json!({"imported":imported}))
}
