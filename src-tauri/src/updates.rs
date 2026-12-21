use crate::*;
use semver::Version;

const REPOSITORY: &str = "trancaodai1651/DoTo-Facebook-Video-Manager";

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
    offer(&app.db(), &release, &installed, installers)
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
