//! What is published: the `...ScreenSaver` repositories on GitHub and their latest releases.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const OWNER: &str = "codegator";
const SUFFIX: &str = "ScreenSaver";
const MAX_AGE: u64 = 6 * 60 * 60;
/// The most that is read of one reply or download.
const MOST_BYTES: u64 = 64 * 1024 * 1024;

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

/// Why something from GitHub could not be had.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Could not reach {url}: {source}")]
    Network {
        url: String,
        #[source]
        source: ureq::Error,
    },
    #[error("GitHub's hourly request limit is used up. Try again later.")]
    RateLimited,
    #[error("{url} answered with status {status}.")]
    Status { url: String, status: u16 },
    #[error("{0} is not somewhere Osrung downloads from.")]
    Untrusted(String),
    #[error("GitHub redirected a download nowhere, or too often.")]
    Redirects,
    #[error("Unexpected reply from GitHub: {0}")]
    Reply(String),
    #[error("Download failed: {0}")]
    Body(#[source] io::Error),
    #[error("The download does not match its checksum, so it was not run.")]
    Checksum,
    #[error("The details of {0} are not as expected, so it was not downloaded.")]
    Unsound(String),
    #[error("Could not save the installer: {0}")]
    Save(#[source] io::Error),
    #[error("GitHub does not list {name} {version}.")]
    NotListed { name: String, version: String },
    #[error("Not the name of a screen saver.")]
    NotASaver,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub fetched_at: u64,
    pub savers: Vec<Saver>,
    /// What GitHub last said about each saver's releases, so that asking again can be answered
    /// with "no change", which does not count against its hourly limit. Keyed by address.
    #[serde(default)]
    pub etags: HashMap<String, String>,
}

impl Saver {
    /// Whether every field that is acted on is of the shape GitHub gives it. What the cache and
    /// the network say is not believed until this holds: the name and version end up in file
    /// names, the address is downloaded from and the page is opened.
    pub fn is_sound(&self) -> bool {
        let repo = format!("https://github.com/{OWNER}/{}", self.name);
        valid_name(&self.name)
            && valid_version(&self.version)
            && valid_sha256(&self.sha256)
            && same_text(&self.page, &repo)
            && starts_with_text(&self.msi_url, &format!("{repo}/releases/download/"))
            && plain_url(&self.msi_url)
            && self.screenshot.as_ref().is_none_or(|url| {
                let raw = format!("https://raw.githubusercontent.com/{OWNER}/{}/", self.name);
                starts_with_text(url, &raw) && plain_url(url)
            })
    }
}

/// A repository name that is safe in a file name: letters, digits, `-` and `_`, ending as the
/// savers' do.
pub fn valid_name(name: &str) -> bool {
    name.len() <= 100
        && name.ends_with(SUFFIX)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Up to four numbers separated by dots, as in a release tag without its `v`.
pub fn valid_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() <= 4
        && parts
            .iter()
            .all(|p| (1..=9).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
}

/// 64 hexadecimal digits.
pub fn valid_sha256(sum: &str) -> bool {
    sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit())
}

fn same_text(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn starts_with_text(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// An address with nothing in it that could lead somewhere else or be read two ways.
fn plain_url(url: &str) -> bool {
    url.bytes()
        .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'%' | b'?' | b'#' | b'@' | b'"'))
        && !url.contains("..")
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

/// The cache is a file the user can write, so what it holds is checked like a reply from the
/// network.
pub fn load_cache() -> Catalog {
    let mut catalog: Catalog = fs::read(data_dir().join("catalog.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    catalog.savers.retain(Saver::is_sound);
    catalog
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
        // Followed by `get`, which checks where each redirect leads.
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into()
}

/// Where Osrung downloads from, and is sent on to: GitHub, and where it keeps release files.
fn trusted_host(url: &str) -> bool {
    const HOSTS: [&str; 5] = [
        "api.github.com",
        "github.com",
        "raw.githubusercontent.com",
        "release-assets.githubusercontent.com",
        "objects.githubusercontent.com",
    ];
    url.strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .is_some_and(|host| HOSTS.contains(&host))
}

/// What GitHub said to a request.
enum Reply {
    Fresh {
        bytes: Vec<u8>,
        etag: Option<String>,
    },
    /// The `etag` that was sent is still current.
    NotModified,
}

/// Asks for `url`, with `etag` if an earlier answer is held, and follows redirects only to
/// GitHub's own hosts.
fn request(agent: &ureq::Agent, url: &str, etag: Option<&str>) -> Result<Reply, Error> {
    let mut url = url.to_string();
    for _ in 0..5 {
        if !trusted_host(&url) {
            return Err(Error::Untrusted(url));
        }
        let mut call = agent.get(&url);
        if let Some(etag) = etag {
            call = call.header("If-None-Match", etag);
        }
        let mut response = call.call().map_err(|source| Error::Network {
            url: url.clone(),
            source,
        })?;
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        match response.status().as_u16() {
            301 | 302 | 303 | 307 | 308 => {
                url = header("location").ok_or(Error::Redirects)?;
            }
            304 => return Ok(Reply::NotModified),
            429 => return Err(Error::RateLimited),
            // GitHub answers 403 both when the limit is used up and for other refusals.
            403 if header("x-ratelimit-remaining").as_deref() == Some("0") => {
                return Err(Error::RateLimited);
            }
            200 => {
                let etag = header("etag");
                let mut bytes = Vec::new();
                // One byte more than the most, to tell a file that is too big from one that fits.
                response
                    .body_mut()
                    .as_reader()
                    .take(MOST_BYTES + 1)
                    .read_to_end(&mut bytes)
                    .map_err(Error::Body)?;
                if bytes.len() as u64 > MOST_BYTES {
                    return Err(Error::Body(io::Error::other("it is too big")));
                }
                return Ok(Reply::Fresh { bytes, etag });
            }
            status => return Err(Error::Status { url, status }),
        }
    }
    Err(Error::Redirects)
}

fn get(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, Error> {
    match request(agent, url, None)? {
        Reply::Fresh { bytes, .. } => Ok(bytes),
        Reply::NotModified => Err(Error::Reply("it said nothing had changed".into())),
    }
}

fn get_json(agent: &ureq::Agent, url: &str) -> Result<Value, Error> {
    serde_json::from_slice(&get(agent, url)?).map_err(|e| Error::Reply(e.to_string()))
}

fn is_saver_repo(repo: &Value) -> bool {
    repo["name"].as_str().is_some_and(valid_name) && repo["fork"] != true && repo["private"] != true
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
    // Sound only if it is also from this repository; `Saver::is_sound` checks that.
    (valid_version(version) && valid_sha256(sha256) && plain_url(url))
        .then(|| (version.into(), url.into(), sha256.to_ascii_lowercase()))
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

/// How many savers are looked into at once.
const AT_ONCE: usize = 6;
/// The most pages of repositories that are read.
const MOST_PAGES: u32 = 20;

/// One saver, from its repository's entry in GitHub's list. `None` if it has no release to
/// install. The address and tag of its releases, if they are to be remembered, come with it.
fn saver_of(
    agent: &ureq::Agent,
    repo: &Value,
    previous: &Catalog,
) -> Result<Option<(Saver, Option<String>)>, Error> {
    let name = repo["name"].as_str().unwrap_or_default();
    let before = previous.savers.iter().find(|s| s.name == name);
    let url = releases_url(name);
    let held = before
        .and_then(|_| previous.etags.get(&url))
        .map(String::as_str);
    let description = repo["description"].as_str().unwrap_or_default();
    let page = repo["html_url"].as_str().unwrap_or_default();

    let (releases, etag) = match request(agent, &url, held)? {
        Reply::NotModified => {
            // Only asked with a tag if there was a saver to go with it.
            return Ok(before.map(|b| {
                let saver = Saver {
                    description: description.into(),
                    page: page.into(),
                    ..b.clone()
                };
                (saver, held.map(str::to_string))
            }));
        }
        Reply::Fresh { bytes, etag } => {
            let releases: Value =
                serde_json::from_slice(&bytes).map_err(|e| Error::Reply(e.to_string()))?;
            (releases, etag)
        }
    };
    let latest = releases.as_array().and_then(|list| {
        list.iter()
            .filter(|r| r["draft"] != true && r["prerelease"] != true)
            .find_map(release_parts)
    });
    let Some((version, msi_url, sha256)) = latest else {
        return Ok(None);
    };
    let raw = format!("https://raw.githubusercontent.com/{OWNER}/{name}/HEAD");
    let screenshot = get(agent, &format!("{raw}/README.md"))
        .ok()
        .and_then(|b| screenshot_path(&String::from_utf8_lossy(&b)).map(|p| format!("{raw}/{p}")))
        .or_else(|| before.and_then(|b| b.screenshot.clone()));
    let saver = Saver {
        name: name.into(),
        description: description.into(),
        page: page.into(),
        version,
        msi_url,
        sha256,
        screenshot,
    };
    Ok(Some((saver, etag)))
}

fn releases_url(name: &str) -> String {
    format!("https://api.github.com/repos/{OWNER}/{name}/releases?per_page=10")
}

/// Asks GitHub what is published now, and caches the answer. What `previous` knows is used for
/// whatever has not changed, and for a saver whose own request fails, so that one saver's trouble
/// does not take the rest of the list with it.
pub fn fetch(previous: &Catalog) -> Result<Catalog, Error> {
    let agent = agent();
    let mut repos = Vec::new();
    for page in 1..=MOST_PAGES {
        let url = format!("https://api.github.com/users/{OWNER}/repos?per_page=100&page={page}");
        let batch = get_json(&agent, &url)?;
        let batch = batch
            .as_array()
            .ok_or_else(|| Error::Reply("not a list".into()))?;
        repos.extend(batch.iter().filter(|r| is_saver_repo(r)).cloned());
        if batch.len() < 100 {
            break;
        }
    }

    let mut catalog = Catalog {
        fetched_at: now(),
        ..Catalog::default()
    };
    let mut failure = None;
    for group in repos.chunks(AT_ONCE) {
        let results: Vec<_> = std::thread::scope(|scope| {
            let workers: Vec<_> = group
                .iter()
                .map(|repo| scope.spawn(|| saver_of(&agent, repo, previous)))
                .collect();
            workers
                .into_iter()
                .map(|w| {
                    w.join()
                        .unwrap_or_else(|_| Err(Error::Reply("a worker failed".into())))
                })
                .collect()
        });
        for (repo, result) in group.iter().zip(results) {
            let name = repo["name"].as_str().unwrap_or_default();
            let found = match result {
                Ok(found) => found,
                Err(Error::RateLimited) => return Err(Error::RateLimited),
                Err(error) => {
                    failure.get_or_insert(error);
                    // What was known before is better than nothing.
                    previous
                        .savers
                        .iter()
                        .find(|s| s.name == name)
                        .map(|s| (s.clone(), previous.etags.get(&releases_url(name)).cloned()))
                }
            };
            // One that is not as GitHub gives them is left out, not trusted.
            if let Some((saver, etag)) = found.filter(|(s, _)| s.is_sound()) {
                if let Some(etag) = etag {
                    catalog.etags.insert(releases_url(name), etag);
                }
                catalog.savers.push(saver);
            }
        }
    }
    if let Some(error) = failure.filter(|_| catalog.savers.is_empty()) {
        return Err(error);
    }
    catalog.savers.sort_by(|a, b| a.name.cmp(&b.name));

    // The cache only saves requests, so failing to write it is not an error.
    let _ = fs::create_dir_all(data_dir());
    if let Ok(json) = serde_json::to_vec_pretty(&catalog) {
        let _ = fs::write(data_dir().join("catalog.json"), json);
    }
    Ok(catalog)
}

/// The checksum GitHub publishes for a saver's installer: asked afresh, from GitHub, by the copy
/// of Osrung that runs with administrator rights, rather than taken from what started it.
pub fn published_sha256(name: &str, version: &str) -> Result<String, Error> {
    if !valid_name(name) || !valid_version(version) {
        return Err(Error::NotASaver);
    }
    let url = format!("https://api.github.com/repos/{OWNER}/{name}/releases?per_page=30");
    let releases = get_json(&agent(), &url)?;
    releases
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(release_parts)
        .find(|(v, ..)| v == version)
        .map(|(.., sha256)| sha256)
        .ok_or_else(|| Error::NotListed {
            name: name.into(),
            version: version.into(),
        })
}

fn screenshot_file(saver: &Saver) -> PathBuf {
    data_dir().join(format!("{}-{}.png", saver.name, saver.version))
}

/// A saver's screenshot, from the cache or else from GitHub.
pub fn screenshot(saver: &Saver) -> Option<Vec<u8>> {
    let url = saver.screenshot.as_ref()?;
    let file = screenshot_file(saver);
    if let Ok(bytes) = fs::read(&file) {
        return Some(bytes);
    }
    let bytes = get(&agent(), url).ok()?;
    let _ = fs::create_dir_all(data_dir());
    // Written whole under another name, then renamed: a file is there only if it is complete,
    // even if two copies are being saved at once or Osrung is stopped part way.
    static PARTS: AtomicU64 = AtomicU64::new(0);
    let part = file.with_extension(format!(
        "{}.{}.part",
        std::process::id(),
        PARTS.fetch_add(1, Ordering::Relaxed)
    ));
    if fs::write(&part, &bytes)
        .and_then(|()| fs::rename(&part, &file))
        .is_err()
    {
        let _ = fs::remove_file(&part);
    }
    Some(bytes)
}

/// Throws away a saver's saved screenshot, for when it turns out not to be a picture.
pub fn forget_screenshot(saver: &Saver) {
    let _ = fs::remove_file(screenshot_file(saver));
}

pub fn matches_checksum(bytes: &[u8], expected: &str) -> bool {
    let actual: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    actual.eq_ignore_ascii_case(expected)
}

/// Downloads a saver's installer and checks it against the release's checksum.
pub fn download(saver: &Saver, folder: &Path) -> Result<PathBuf, Error> {
    if !saver.is_sound() {
        return Err(Error::Unsound(saver.name.clone()));
    }
    let bytes = get(&agent(), &saver.msi_url)?;
    if !matches_checksum(&bytes, &saver.sha256) {
        return Err(Error::Checksum);
    }
    let file = folder.join(format!("{}-{}-x64.msi", saver.name, saver.version));
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(&file, bytes))
        .map_err(Error::Save)?;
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
             "digest": "sha256:ABABABABABABABABABABABABABABABABABABABABABABABABABABABABABABABAB"},
        ]});
        assert_eq!(
            release_parts(&release),
            Some(("0.3.0".into(), "https://x/a.msi".into(), "ab".repeat(32)))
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

    fn saver() -> Saver {
        Saver {
            name: "KoiPondScreenSaver".into(),
            description: String::new(),
            page: "https://github.com/CodeGator/KoiPondScreenSaver".into(),
            version: "0.3.0".into(),
            msi_url: "https://github.com/CodeGator/KoiPondScreenSaver/releases/download/v0.3.0/\
                      KoiPond-0.3.0-x64.msi"
                .into(),
            sha256: "ab".repeat(32),
            screenshot: Some(
                "https://raw.githubusercontent.com/CodeGator/KoiPondScreenSaver/HEAD/docs/images/a.png"
                    .into(),
            ),
        }
    }

    #[test]
    fn trusts_only_savers_as_github_gives_them() {
        assert!(saver().is_sound());
        let bad: [fn(&mut Saver); 9] = [
            |s| s.version = r"1.0\..\..\x".into(),
            |s| s.version = "../1".into(),
            |s| s.name = r"..\evilScreenSaver".into(),
            |s| s.sha256 = "zz".repeat(32),
            |s| s.page = "file:///C:/Windows/System32/calc.exe".into(),
            |s| s.msi_url = "https://evil.example/KoiPond-0.3.0-x64.msi".into(),
            |s| {
                s.msi_url = "https://github.com/CodeGator/KoiPondScreenSaver/releases/download/../../../x.msi".into()
            },
            |s| {
                s.msi_url =
                    "https://github.com/CodeGator/OtherScreenSaver/releases/download/v1/a.msi"
                        .into()
            },
            |s| s.screenshot = Some("https://evil.example/a.png".into()),
        ];
        for (i, change) in bad.iter().enumerate() {
            let mut s = saver();
            change(&mut s);
            assert!(!s.is_sound(), "case {i}");
        }
    }

    #[test]
    fn follows_redirects_only_to_github() {
        assert!(trusted_host("https://github.com/CodeGator/x"));
        assert!(trusted_host(
            "https://release-assets.githubusercontent.com/a?b=c"
        ));
        for url in [
            "http://github.com/x",
            "https://github.com.evil.example/x",
            "https://evil.example/github.com/",
            "https://user@github.com/x",
            "ftp://github.com/x",
        ] {
            assert!(!trusted_host(url), "{url}");
        }
    }

    #[test]
    fn reads_only_sound_releases() {
        let release = |tag: &str, url: &str, digest: &str| {
            json!({"tag_name": tag, "assets": [
                {"name": "A-x64.msi", "browser_download_url": url, "digest": digest}]})
        };
        assert!(
            release_parts(&release(
                "v1.0.0",
                "https://x/a.msi",
                &format!("sha256:{}", "a".repeat(64))
            ))
            .is_some()
        );
        assert!(
            release_parts(&release(
                r"v1\..\x",
                "https://x/a.msi",
                &format!("sha256:{}", "a".repeat(64))
            ))
            .is_none()
        );
        assert!(release_parts(&release("v1.0.0", "https://x/a.msi", "sha256:abc")).is_none());
    }

    #[test]
    fn names_what_went_wrong() {
        assert!(
            Error::RateLimited
                .to_string()
                .contains("hourly request limit")
        );
        let status = Error::Status {
            url: "https://github.com/x".into(),
            status: 403,
        };
        assert_eq!(
            status.to_string(),
            "https://github.com/x answered with status 403."
        );
        assert!(Error::Checksum.to_string().contains("checksum"));
    }

    #[test]
    fn keeps_a_screenshot_whole() {
        let name = format!("TestScreenSaver{}", std::process::id());
        let mut s = saver();
        s.name = name;
        let file = screenshot_file(&s);
        fs::create_dir_all(data_dir()).unwrap();
        fs::write(&file, b"not a picture").unwrap();
        assert_eq!(screenshot(&s).as_deref(), Some(&b"not a picture"[..]));
        forget_screenshot(&s);
        assert!(!file.exists());
    }

    #[test]
    fn checks_the_checksum() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(matches_checksum(b"abc", abc));
        assert!(!matches_checksum(b"abd", abc));
    }
}
