//! What is published: the `...ScreenSaver` repositories on GitHub and their latest releases.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const OWNER: &str = "codegator";
const SUFFIX: &str = "ScreenSaver";
const MAX_AGE: u64 = 6 * 60 * 60;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saver {
    pub name: String,
    pub description: String,
    pub page: String,
    pub version: String,
    pub msi_url: String,
    pub sha256: String,
    pub screenshot: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Catalog {
    pub fetched_at: u64,
    pub savers: Vec<Saver>,
}

impl Catalog {
    pub fn is_stale(&self) -> bool {
        now().saturating_sub(self.fetched_at) > MAX_AGE
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Where the cache and the downloads live.
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("CodeGator")
        .join("Osrung")
}

pub fn load_cache() -> Catalog {
    fs::read(data_dir().join("catalog.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Windows' own TLS and trusted certificates.
pub fn tls() -> ureq::tls::TlsConfig {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(tls())
        .https_only(true)
        .user_agent("Osrung")
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into()
}

fn get(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let mut response = agent
        .get(url)
        .call()
        .map_err(|e| format!("Could not reach {url}: {e}"))?;
    let status = response.status().as_u16();
    if status == 403 || status == 429 {
        return Err("GitHub's hourly request limit is used up. Try again later.".into());
    }
    if status != 200 {
        return Err(format!("{url} answered with status {status}."));
    }
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(64 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Download failed: {e}"))?;
    Ok(bytes)
}

fn get_json(agent: &ureq::Agent, url: &str) -> Result<Value, String> {
    serde_json::from_slice(&get(agent, url)?).map_err(|e| format!("Unexpected reply: {e}"))
}

fn is_saver_repo(repo: &Value) -> bool {
    repo["name"].as_str().is_some_and(|n| n.ends_with(SUFFIX))
        && repo["fork"] != true
        && repo["private"] != true
}

/// The version and the x64 installer of a release, if it has one with a checksum.
fn release_parts(release: &Value) -> Option<(String, String, String)> {
    let version = release["tag_name"].as_str()?.trim_start_matches('v');
    let msi = release["assets"]
        .as_array()?
        .iter()
        .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("x64.msi")))?;
    let url = msi["browser_download_url"].as_str()?;
    let sha256 = msi["digest"].as_str()?.strip_prefix("sha256:")?;
    Some((version.into(), url.into(), sha256.into()))
}

/// The first picture under `docs/images` that the README shows, other than the settings dialog.
fn screenshot_path(readme: &str) -> Option<&str> {
    readme.match_indices("docs/images/").find_map(|(start, _)| {
        let rest = &readme[start..];
        let end = rest.find(|c: char| c.is_whitespace() || "\"')>?#".contains(c))?;
        let path = &rest[..end];
        (path.ends_with(".png") && !path.ends_with("/settings.png") && !path.contains(".."))
            .then_some(path)
    })
}

/// Asks GitHub what is published now, and caches the answer.
pub fn fetch() -> Result<Catalog, String> {
    let agent = agent();
    let mut repos = Vec::new();
    for page in 1.. {
        let url = format!("https://api.github.com/users/{OWNER}/repos?per_page=100&page={page}");
        let batch = get_json(&agent, &url)?;
        let batch = batch.as_array().ok_or("Unexpected reply from GitHub.")?;
        repos.extend(batch.iter().filter(|r| is_saver_repo(r)).cloned());
        if batch.len() < 100 {
            break;
        }
    }

    let mut savers = Vec::new();
    for repo in &repos {
        let name = repo["name"].as_str().unwrap_or_default();
        let url = format!("https://api.github.com/repos/{OWNER}/{name}/releases?per_page=10");
        let releases = get_json(&agent, &url)?;
        let latest = releases.as_array().and_then(|list| {
            list.iter()
                .filter(|r| r["draft"] != true && r["prerelease"] != true)
                .find_map(release_parts)
        });
        let Some((version, msi_url, sha256)) = latest else {
            continue;
        };
        let raw = format!("https://raw.githubusercontent.com/{OWNER}/{name}/HEAD");
        let screenshot = get(&agent, &format!("{raw}/README.md")).ok().and_then(|b| {
            screenshot_path(&String::from_utf8_lossy(&b)).map(|p| format!("{raw}/{p}"))
        });
        savers.push(Saver {
            name: name.into(),
            description: repo["description"].as_str().unwrap_or_default().into(),
            page: repo["html_url"].as_str().unwrap_or_default().into(),
            version,
            msi_url,
            sha256,
            screenshot,
        });
    }
    savers.sort_by(|a, b| a.name.cmp(&b.name));

    let catalog = Catalog {
        fetched_at: now(),
        savers,
    };
    // The cache only saves requests, so failing to write it is not an error.
    let _ = fs::create_dir_all(data_dir());
    if let Ok(json) = serde_json::to_vec_pretty(&catalog) {
        let _ = fs::write(data_dir().join("catalog.json"), json);
    }
    Ok(catalog)
}

/// A saver's screenshot, from the cache or else from GitHub.
pub fn screenshot(saver: &Saver) -> Option<Vec<u8>> {
    let url = saver.screenshot.as_ref()?;
    let file = data_dir().join(format!("{}-{}.png", saver.name, saver.version));
    if let Ok(bytes) = fs::read(&file) {
        return Some(bytes);
    }
    let bytes = get(&agent(), url).ok()?;
    let _ = fs::create_dir_all(data_dir());
    let _ = fs::write(file, &bytes);
    Some(bytes)
}

pub fn matches_checksum(bytes: &[u8], expected: &str) -> bool {
    let actual: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    actual.eq_ignore_ascii_case(expected)
}

/// Downloads a saver's installer and checks it against the release's checksum.
pub fn download(saver: &Saver, folder: &Path) -> Result<PathBuf, String> {
    let bytes = get(&agent(), &saver.msi_url)?;
    if !matches_checksum(&bytes, &saver.sha256) {
        return Err("The download does not match its checksum, so it was not run.".into());
    }
    let file = folder.join(format!("{}-{}-x64.msi", saver.name, saver.version));
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&file, bytes))
        .map_err(|e| format!("Could not save the installer: {e}"))?;
    Ok(real_path(&file))
}

/// Where a file really is. Windows Installer is a separate service, and when this program runs
/// inside a packaged app, files it saves under AppData are kept somewhere the service does not
/// look unless given the real path.
fn real_path(file: &Path) -> PathBuf {
    let Ok(full) = fs::canonicalize(file) else {
        return file.to_path_buf();
    };
    // Drop the `\\?\` prefix, which Windows Installer does not accept.
    match full.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(plain) if !plain.starts_with("UNC") => plain.into(),
        _ => full,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_saver_repositories() {
        assert!(is_saver_repo(&json!({"name": "KoiPondScreenSaver"})));
        assert!(!is_saver_repo(&json!({"name": "Osrung"})));
        assert!(!is_saver_repo(
            &json!({"name": "OldScreenSaver", "fork": true})
        ));
    }

    #[test]
    fn reads_a_release() {
        let release = json!({"tag_name": "v0.3.0", "assets": [
            {"name": "A-0.3.0-x64-portable.zip"},
            {"name": "A-0.3.0-x64.msi", "browser_download_url": "https://x/a.msi",
             "digest": "sha256:abc"},
        ]});
        assert_eq!(
            release_parts(&release),
            Some(("0.3.0".into(), "https://x/a.msi".into(), "abc".into()))
        );
        assert_eq!(
            release_parts(&json!({"tag_name": "v1", "assets": []})),
            None
        );
    }

    #[test]
    fn finds_the_screenshot() {
        let readme = "![logo](assets/codegator.png)\n![s](docs/images/settings.png)\n\
                      <img src=\"docs/images/ink.png\">";
        assert_eq!(screenshot_path(readme), Some("docs/images/ink.png"));
        assert_eq!(
            screenshot_path("![a](docs/images/a.png)"),
            Some("docs/images/a.png")
        );
        assert_eq!(screenshot_path("no pictures"), None);
    }

    #[test]
    fn gives_windows_installer_a_plain_path() {
        let file = std::env::temp_dir().join(format!("osrung-path-{}", std::process::id()));
        fs::write(&file, "x").unwrap();
        let real = real_path(&file);
        assert!(!real.to_string_lossy().starts_with(r"\\?\"));
        assert_eq!(fs::read(&real).unwrap(), b"x");
        fs::remove_file(&file).unwrap();
    }

    #[test]
    fn checks_the_checksum() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(matches_checksum(b"abc", abc));
        assert!(!matches_checksum(b"abd", abc));
    }
}
