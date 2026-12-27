//! Updating several savers with one admin prompt.
//!
//! The window downloads the installers, then starts this program again as administrator with
//! [`SWITCH`] to run them. The installers wait in a folder the user can write to, so the
//! administrator copy checks each one again, and holds it open so it cannot change, while
//! Windows Installer runs it.

use crate::catalog::{self, Saver};
use crate::system;
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

pub const SWITCH: &str = "--install-batch";

/// Lets others read the file, but not write, rename or delete it.
const FILE_SHARE_READ: u32 = 1;

/// Opens the installer and checks it. It stays unchangeable while the returned file is open.
fn lock_checked(path: &Path, sha256: &str) -> Option<File> {
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    catalog::matches_checksum(&bytes, sha256).then_some(file)
}

/// The administrator's side. `args` are pairs of installer and checksum. Returns the exit code.
/// The saver's name and version, from an installer's file name as [`catalog::download`] makes it.
fn named(path: &Path) -> Option<(&str, &str)> {
    let stem = path.file_name()?.to_str()?.strip_suffix("-x64.msi")?;
    let (name, version) = stem.rsplit_once('-')?;
    (catalog::valid_name(name) && catalog::valid_version(version)).then_some((name, version))
}

/// Whether to install `path`. This copy has administrator rights, and what it is told on its
/// command line comes from a process that has not, so the checksum it is given is not enough:
/// GitHub is asked what the checksum of that saver's release is.
fn permitted(
    path: &Path,
    sha256: &str,
    published: impl FnOnce(&str, &str) -> Result<String, catalog::Error>,
) -> bool {
    let Some((name, version)) = named(path) else {
        return false;
    };
    catalog::valid_sha256(sha256)
        && published(name, version).is_ok_and(|sum| sum.eq_ignore_ascii_case(sha256))
}

pub fn run(args: &[OsString]) -> i32 {
    let mut code = 0;
    for pair in args.chunks(2) {
        let [path, sha256] = pair else { return 1 };
        let path = Path::new(path);
        let sha256 = sha256
            .to_str()
            .filter(|s| permitted(path, s, catalog::published_sha256));
        let Some(_lock) = sha256.and_then(|s| lock_checked(path, s)) else {
            code = 1;
            continue;
        };
        // The last failure's code tells the window why.
        if let Err(failure) = system::install(path) {
            code = failure.code() as i32;
        }
    }
    code
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// The command line for [`run`]. Windows paths cannot contain quotes, and neither can checksums.
fn parameters(installers: &[(PathBuf, String)]) -> OsString {
    let mut line = OsString::from(SWITCH);
    for (path, sha256) in installers {
        line.push(" \"");
        line.push(path);
        line.push("\" ");
        line.push(sha256);
    }
    line
}

/// Starts this program as administrator to run the installers, and waits for it.
/// The longest Osrung waits for the administrator copy: a few installers, with their prompts.
const LONGEST: u32 = 30 * 60 * 1000;

/// Why the administrator copy could not be run or waited for.
#[derive(Debug, thiserror::Error)]
enum ElevateError {
    #[error("Cancelled.")]
    Cancelled,
    #[error("Could not find this program: {0}")]
    Program(#[source] std::io::Error),
    #[error("Could not ask for administrator rights: {0}")]
    Start(#[source] std::io::Error),
    #[error("Windows did not say how the update is going, so Osrung cannot wait for it.")]
    NoProcess,
    #[error("Windows is still installing the updates. Look again in a while.")]
    StillRunning,
}

fn run_elevated(installers: &[(PathBuf, String)]) -> Result<u32, ElevateError> {
    let program = std::env::current_exe().map_err(ElevateError::Program)?;
    let (verb, file) = (wide("runas".as_ref()), wide(program.as_os_str()));
    let parameters = wide(&parameters(installers));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        lpParameters: parameters.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: The strings are NUL terminated and outlive the call.
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let error = std::io::Error::last_os_error();
        return Err(if error.raw_os_error() == Some(ERROR_CANCELLED as i32) {
            ElevateError::Cancelled
        } else {
            ElevateError::Start(error)
        });
    }
    // Windows may have started the program without giving a handle to wait on.
    if info.hProcess.is_null() {
        return Err(ElevateError::NoProcess);
    }
    let mut code = 1;
    // SAFETY: ShellExecuteExW succeeded and, with SEE_MASK_NOCLOSEPROCESS, gave a process handle
    // (checked above), which is closed only here.
    let waited = unsafe {
        let waited = WaitForSingleObject(info.hProcess, LONGEST);
        if waited == WAIT_OBJECT_0 {
            GetExitCodeProcess(info.hProcess, &mut code);
        }
        CloseHandle(info.hProcess);
        waited
    };
    if waited != WAIT_OBJECT_0 {
        // It goes on running; what it has installed shows at the next look.
        return Err(ElevateError::StillRunning);
    }
    // Which ones failed is worked out from what is installed afterwards.
    Ok(code)
}

/// Downloads and installs the latest release of each saver.
pub fn update_all(
    savers: &[Saver],
    folder: &Path,
    progress: impl Fn(String),
) -> Result<String, String> {
    let mut installers = Vec::new();
    let mut problem = None;
    for (i, saver) in savers.iter().enumerate() {
        progress(format!(
            "Downloading {} of {}: {}...",
            i + 1,
            savers.len(),
            saver.name
        ));
        match catalog::download(saver, folder) {
            Ok(msi) => installers.push((msi, saver.sha256.clone())),
            Err(error) => problem = Some(error.to_string()),
        }
    }
    if installers.is_empty() {
        return Err(problem.unwrap_or_else(|| "There was nothing to update.".into()));
    }

    progress(format!("Installing {} updates...", installers.len()));
    let result = run_elevated(&installers);
    // Only once it has ended: before that, they are still wanted. A leftover installer is
    // harmless.
    if result.is_ok() {
        for (msi, _) in &installers {
            let _ = std::fs::remove_file(msi);
        }
    }
    let code = result.map_err(|e| e.to_string())?;
    // 1 is the administrator copy's own "failed", which says no more than the list of names.
    if code > 1 {
        problem = Some(system::explain(code));
    }

    let installed = system::installed();
    summary(savers.len(), &system::outdated(savers, &installed), problem)
}

fn summary(total: usize, left: &[&Saver], problem: Option<String>) -> Result<String, String> {
    if left.is_empty() {
        return Ok(format!("Updated {total} of {total}."));
    }
    let names: Vec<_> = left.iter().map(|s| s.name.as_str()).collect();
    let mut text = format!(
        "Updated {} of {total}. Not updated: {}.",
        total - left.len(),
        names.join(", ")
    );
    if let Some(problem) = problem {
        text = format!("{text} {problem}");
    }
    Err(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_paths_for_the_administrator_copy() {
        let installers = [(PathBuf::from(r"C:\a b\x.msi"), "abc".to_string())];
        assert_eq!(
            parameters(&installers),
            OsString::from(r#"--install-batch "C:\a b\x.msi" abc"#)
        );
    }

    fn saver(name: &str) -> Saver {
        Saver {
            name: name.into(),
            description: String::new(),
            page: String::new(),
            version: "1.0.0".into(),
            msi_url: String::new(),
            sha256: String::new(),
            screenshot: None,
        }
    }

    #[test]
    fn says_how_many_were_updated_and_which_were_not() {
        assert_eq!(summary(3, &[], None), Ok("Updated 3 of 3.".into()));
        let (a, b) = (saver("AScreenSaver"), saver("BScreenSaver"));
        assert_eq!(
            summary(3, &[&a, &b], None),
            Err("Updated 1 of 3. Not updated: AScreenSaver, BScreenSaver.".into())
        );
        let said = summary(2, &[&a], Some("Cancelled.".into())).unwrap_err();
        assert_eq!(
            said,
            "Updated 1 of 2. Not updated: AScreenSaver. Cancelled."
        );
    }

    #[test]
    fn says_why_the_administrator_copy_was_not_waited_for() {
        assert_eq!(ElevateError::Cancelled.to_string(), "Cancelled.");
        assert!(
            ElevateError::StillRunning
                .to_string()
                .contains("still installing")
        );
        assert!(ElevateError::NoProcess.to_string().contains("cannot wait"));
    }

    #[test]
    fn installs_only_what_github_publishes() {
        let sum = "ab".repeat(32);
        let installer = Path::new(r"C:\x\KoiPondScreenSaver-0.3.0-x64.msi");
        let says = |s: String| move |_: &str, _: &str| Ok(s);
        assert!(permitted(installer, &sum, says(sum.clone())));
        // A checksum that is not the published one, as for a file someone swapped in.
        assert!(!permitted(installer, &"cd".repeat(32), says(sum.clone())));
        // Not asked about, or not answered.
        assert!(!permitted(
            Path::new(r"C:\x\evil.msi"),
            &sum,
            says(sum.clone())
        ));
        assert!(!permitted(installer, &sum, |_, _| Err(
            catalog::Error::NotASaver
        )));
        assert!(!permitted(installer, "abc", says("abc".into())));
        let asked = std::cell::RefCell::new(None);
        permitted(installer, &sum, |n, v| {
            *asked.borrow_mut() = Some((n.to_string(), v.to_string()));
            Err(catalog::Error::NotASaver)
        });
        assert_eq!(
            asked.take(),
            Some(("KoiPondScreenSaver".into(), "0.3.0".into()))
        );
    }

    #[test]
    fn holds_a_checked_file_unchanged() {
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let path = std::env::temp_dir().join(format!("osrung-{}.msi", std::process::id()));
        std::fs::write(&path, "abc").unwrap();
        assert!(lock_checked(&path, "0000").is_none());
        let lock = lock_checked(&path, abc).unwrap();
        assert!(std::fs::write(&path, "abd").is_err());
        assert!(std::fs::remove_file(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"abc");
        drop(lock);
        std::fs::remove_file(&path).unwrap();
    }
}
