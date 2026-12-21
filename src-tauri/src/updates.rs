use crate::*;
use semver::Version;
use tauri_plugin_updater::UpdaterExt;

const REPOSITORY: &str = "trancaodai1651/DoTo-Facebook-Video-Manager";
const MANIFEST: &str = "latest.json";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
}

pub fn parse_version(tag: &str) -> Option<Version> {
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    version.pre.is_empty().then_some(version)
}

pub fn release_url(tag: &str) -> String {
    format!("https://github.com/{REPOSITORY}/releases/tag/{tag}")
}

pub async fn check(app: &App) -> Result<Value> {
    let client = reqwest::Client::builder()
        .user_agent("DoTo-Facebook-Video-Manager")
        .timeout(std::time::Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let release: Release = client
        .get(format!(
            "https://api.github.com/repos/{REPOSITORY}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let installers: &[&str] = if cfg!(target_os = "windows") {
        &[
            "DoTo-Facebook-Video-Manager-Setup.exe",
            "DoTo-Facebook-Video-Manager.msi",
        ]
    } else if cfg!(target_os = "macos") {
        &["DoTo-Facebook-Video-Manager-macOS-Universal.dmg"]
    } else {
        &[]
    };
    let installed = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let mut result = offer(&app.db(), &release, &installed, installers)?;
    if !result.is_null() {
        result["automatic"] = json!(
            has_key(app)
                && update_package().is_some_and(|(_, file)| uploaded(&release, file))
                && uploaded(&release, MANIFEST)
        );
    }
    Ok(result)
}

fn uploaded(release: &Release, file: &str) -> bool {
    release
        .assets
        .iter()
        .any(|asset| asset.state == "uploaded" && asset.name == file)
}

fn has_key(app: &App) -> bool {
    app.handle.as_ref().is_some_and(|desktop| {
        desktop
            .config()
            .plugins
            .0
            .get("updater")
            .and_then(|config| config["pubkey"].as_str())
            .is_some_and(|key| !key.trim().is_empty())
    })
}

#[cfg(target_os = "windows")]
fn update_package() -> Option<(&'static str, &'static str)> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let msi = std::env::var_os("LOCALAPPDATA").map(|data| {
        std::path::PathBuf::from(data)
            .join("Programs")
            .join("DoTo Facebook Video Manager")
    });
    if dir.join("uninstall.exe").is_file() {
        Some((
            "windows-x86_64-nsis",
            "DoTo-Facebook-Video-Manager-Setup.exe",
        ))
    } else if msi
        .and_then(|dir| dir.canonicalize().ok())
        .is_some_and(|path| dir.canonicalize().is_ok_and(|actual| actual == path))
    {
        Some(("windows-x86_64-msi", "DoTo-Facebook-Video-Manager.msi"))
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
fn update_package() -> Option<(&'static str, &'static str)> {
    Some(("darwin-universal", "DoTo-Facebook-Video-Manager.app.tar.gz"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn update_package() -> Option<(&'static str, &'static str)> {
    None
}

fn asset_url(tag: &str, file: &str) -> Result<url::Url> {
    Ok(format!("https://github.com/{REPOSITORY}/releases/download/{tag}/{file}").parse()?)
}

pub async fn install(app: &App, tag: &str) -> Result<Value> {
    let version = parse_version(tag).context("[DOTO-UPDATE-VERSION] Phiên bản không hợp lệ.")?;
    let _guard = app.serial.lock().await;
    ensure!(
        !app.busy.load(Ordering::SeqCst),
        "[DOTO-UPDATE-BUSY] Hãy tạm dừng tác vụ trước khi cập nhật."
    );
    let desktop = app
        .handle
        .as_ref()
        .context("[DOTO-UPDATE-DESKTOP] Chỉ dùng trên desktop.")?;
    let current = check(app)
        .await
        .map_err(|_| anyhow!("[DOTO-UPDATE-CHECK] Không đọc được GitHub Release."))?;
    ensure!(
        current["tag"] == tag && current["automatic"] == true,
        "[DOTO-UPDATE-UNAVAILABLE] Bản cập nhật hiện không có gói tự cài đã ký cho bộ cài này."
    );
    let (target, file) =
        update_package().context("[DOTO-UPDATE-PACKAGE] Không xác định được bộ cài hiện tại.")?;
    let updater = desktop
        .updater_builder()
        .target(target)
        .endpoints(vec![asset_url(tag, MANIFEST)?])?
        .timeout(std::time::Duration::from_secs(180))
        .no_proxy()
        .build()
        .map_err(|_| anyhow!("[DOTO-UPDATE-CONFIG] Cấu hình tự cập nhật không hợp lệ."))?;
    let update = updater
        .check()
        .await
        .ok()
        .flatten()
        .context("[DOTO-UPDATE-MANIFEST] Không đọc được thông tin gói cập nhật đã ký.")?;
    ensure!(
        update.version == version.to_string() && update.download_url == asset_url(tag, file)?,
        "[DOTO-UPDATE-MANIFEST] Gói cập nhật không trùng với phiên bản đã chọn."
    );
    let bytes = update.download(|_, _| {}, || {}).await.map_err(|_| {
        anyhow!("[DOTO-UPDATE-DOWNLOAD] Không tải được gói cập nhật hoặc chữ ký không hợp lệ.")
    })?;
    update.install(bytes)
        .map_err(|_| anyhow!("[DOTO-UPDATE-INSTALL] Không cài được bản cập nhật. Kiểm tra quyền ghi của thư mục cài đặt."))?;
    #[cfg(target_os = "macos")]
    desktop.request_restart();
    Ok(Value::Null)
}

fn offer(
    db: &Connection,
    release: &Release,
    installed: &Version,
    installers: &[&str],
) -> Result<Value> {
    let Some(version) = parse_version(&release.tag_name) else {
        return Ok(Value::Null);
    };
    if release.draft
        || release.prerelease
        || !version.cmp_precedence(installed).is_gt()
        || !release
            .assets
            .iter()
            .any(|asset| asset.state == "uploaded" && installers.contains(&asset.name.as_str()))
    {
        return Ok(Value::Null);
    }
    let skipped: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM skipped_updates WHERE version=?)",
        [version.to_string()],
        |row| row.get(0),
    )?;
    Ok(if skipped {
        Value::Null
    } else {
        json!({"tag":release.tag_name,"version":version.to_string()})
    })
}

pub fn skip(db: &Connection, version: &Version) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO skipped_updates(version) VALUES(?)",
        [version.to_string()],
    )?;
    Ok(())
}

#[test]
fn offers_only_newer_stable_releases_with_an_installer_and_respects_skip() {
    let app = crate::tests::fixture();
    let db = app.db();
    let installed = Version::parse("1.9.0").unwrap();
    let mut release = Release {
        tag_name: "v1.10.0".into(),
        draft: false,
        prerelease: false,
        assets: vec![Asset {
            name: "setup.exe".into(),
            state: "uploaded".into(),
        }],
    };
    assert_eq!(
        offer(&db, &release, &installed, &["setup.exe"]).unwrap()["version"],
        "1.10.0"
    );
    skip(&db, &parse_version(&release.tag_name).unwrap()).unwrap();
    assert!(offer(&db, &release, &installed, &["setup.exe"])
        .unwrap()
        .is_null());
    release.tag_name = "v1.11.0".into();
    assert!(!offer(&db, &release, &installed, &["setup.exe"])
        .unwrap()
        .is_null());
    assert!(offer(&db, &release, &installed, &["other.dmg"])
        .unwrap()
        .is_null());
    release.prerelease = true;
    assert!(offer(&db, &release, &installed, &["setup.exe"])
        .unwrap()
        .is_null());
    release.prerelease = false;
    release.tag_name = "v1.8.9".into();
    assert!(offer(&db, &release, &installed, &["setup.exe"])
        .unwrap()
        .is_null());
    assert!(parse_version("v1.2.3/../").is_none());
}
