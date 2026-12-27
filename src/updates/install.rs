//! Installing a downloaded update. A running program cannot be replaced, so a
//! copy of Osrung in the temporary files (the "helper") does it: it waits for
//! the app to close, runs the installer with only its progress bar, and starts
//! Osrung again, telling it how it went.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use winreg::RegKey;
use winreg::enums::HKEY_LOCAL_MACHINE;

use super::download::{self, Ready};

/// The argument that makes Osrung the helper; the job file follows it.
pub const INSTALL: &str = "--install-update";
/// The argument Osrung is started with afterwards; the report follows it.
pub const AFTER: &str = "--after-update";

/// The files of an update, in its folder with the installer.
pub(super) const HELPER: &str = "osrung-update.exe";
pub(super) const JOB: &str = "job.json";
pub(super) const REPORT: &str = "report.json";
pub(super) const LOG: &str = "install.log";

/// What Osrung is called as a running program.
const PROGRAM: &str = "osrung.exe";
/// Keeps a program from opening a console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The longest the helper waits for the app to close.
const CLOSING: Duration = Duration::from_secs(120);
/// How old an update's folder is before another start deletes it.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// What the helper is to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub version: String,
    pub installer: PathBuf,
    pub sha256: String,
    /// The program to start again.
    pub app: PathBuf,
    /// The running app, which has to close first.
    pub pid: u32,
}

/// How the installing went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Installed,
    /// Installed, but Windows has to restart to finish.
    RestartNeeded,
    Cancelled,
    /// Why not.
    Failed(String),
}

/// What the helper tells the app it starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub version: String,
    pub outcome: Outcome,
    /// The installer's own account of it.
    pub log: PathBuf,
}

/// Whether the program running is the installed one, which an installer can
/// replace. A portable or development copy is not.
pub fn installed_here() -> bool {
    let Ok(program) = std::env::current_exe() else {
        return false;
    };
    install_folder().is_some_and(|folder| is_installed(&program, &folder))
}

/// Where the installer last put Osrung, which it writes to the registry
/// (`installer/osrung.wxs`).
fn install_folder() -> Option<PathBuf> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"Software\CodeGator\Osrung")
        .and_then(|key| key.get_value::<String, _>("InstallFolder"))
        .ok()
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
}

/// Whether `program` is the one the installer put in `folder`.
fn is_installed(program: &Path, folder: &Path) -> bool {
    path_eq(program, &folder.join(PROGRAM))
}

/// Whether two paths name the same file, as Windows compares them.
fn path_eq(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| {
        let p: PathBuf = p.components().collect();
        p.to_string_lossy().to_lowercase()
    };
    plain(a) == plain(b)
}

/// A program run without a console window of its own.
fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// The running processes: each one's id and the name of its program file.
fn processes() -> Result<Vec<(u32, String)>, String> {
    // SAFETY: The snapshot handle is checked, is used only for the two calls that read it, and is
    // closed on every path out. The entry is zeroed and given its size, as those calls require,
    // and the name in it is read only as far as its NUL.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = Vec::new();
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            let name = &entry.szExeFile;
            let length = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            found.push((
                entry.th32ProcessID,
                String::from_utf16_lossy(&name[..length]),
            ));
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        Ok(found)
    }
}

/// Whether another copy of Osrung is running.
///
/// # Errors
///
/// If Windows cannot be asked.
pub fn others_running() -> Result<bool, String> {
    let ours = std::process::id();
    Ok(processes()?
        .iter()
        .any(|(id, name)| *id != ours && name.eq_ignore_ascii_case(PROGRAM)))
}

fn write(path: &Path, what: &impl Serialize) -> std::io::Result<()> {
    std::fs::write(
        path,
        serde_json::to_vec(what).map_err(std::io::Error::other)?,
    )
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Put the helper beside the downloaded installer, with its job. Gives the
/// helper and the job file.
///
/// # Errors
///
/// If the files cannot be written.
pub fn prepare(ready: &Ready) -> std::io::Result<(PathBuf, PathBuf)> {
    let app = std::env::current_exe()?;
    let helper = ready.folder.join(HELPER);
    std::fs::copy(&app, &helper)?;
    let job = ready.folder.join(JOB);
    write(
        &job,
        &Job {
            version: ready.version.clone(),
            installer: ready.installer.clone(),
            sha256: ready.sha256.clone(),
            app,
            pid: std::process::id(),
        },
    )?;
    Ok((helper, job))
}

/// Start the helper, which goes on after the app has closed.
///
/// # Errors
///
/// If it cannot be started.
pub fn launch(helper: &Path, job: &Path) -> std::io::Result<()> {
    quiet(helper)
        .arg(INSTALL)
        .arg(job)
        // Not the update's folder, which could then not be deleted.
        .current_dir(std::env::temp_dir())
        .spawn()
        .map(drop)
}

/// What the installer's exit code means.
fn outcome_of(code: Option<i32>) -> Outcome {
    match code {
        Some(0) => Outcome::Installed,
        // ERROR_SUCCESS_REBOOT_REQUIRED.
        Some(3010) => Outcome::RestartNeeded,
        // ERROR_INSTALL_USEREXIT.
        Some(1602) => Outcome::Cancelled,
        // ERROR_INSTALL_ALREADY_RUNNING.
        Some(1618) => Outcome::Failed(
            "Windows is installing something else. Try again when it has finished.".into(),
        ),
        Some(code) => Outcome::Failed(format!(
            "The installer stopped with error {code}. This also happens when the \
             administrator's permission is not given."
        )),
        None => Outcome::Failed("The installer was stopped.".into()),
    }
}

/// Open `path` for reading so that no one can change or replace it while it
/// is held.
fn hold(path: &Path) -> std::io::Result<File> {
    // FILE_SHARE_READ, and nothing else.
    OpenOptions::new().read(true).share_mode(1).open(path)
}

/// Run the installer of `job`, if it is still the file that was checked.
/// `run` is given the installer and the log, and gives the exit code.
fn install(
    job: &Job,
    log: &Path,
    others: impl FnOnce() -> Result<bool, String>,
    signed: impl FnOnce(&str) -> Result<String, String>,
    run: impl FnOnce(&Path, &Path) -> std::io::Result<Option<i32>>,
) -> Outcome {
    let failed = |why: String| Outcome::Failed(why);
    match others() {
        Ok(false) => {}
        Ok(true) => return failed("Another copy of Osrung was running.".into()),
        Err(e) => return failed(format!("Windows could not list what is running: {e}")),
    }
    // The job file is in a folder anyone running as this user can write to, so what it says the
    // checksum is, is not believed: the release's signed checksum file is read again.
    let version_ok = super::Version::parse(&job.version).is_some_and(|v| v.released);
    if !version_ok {
        return failed("The job does not name a version.".into());
    }
    let expected = match signed(&job.version) {
        Ok(sum) => sum,
        Err(why) => return failed(format!("The release's signed checksum was not had: {why}")),
    };
    // Held until the installer has finished with it.
    let held = hold(&job.installer);
    let sum = held.as_ref().ok().map(download::sha256_of);
    match sum {
        Some(Ok(sum)) if sum == job.sha256 && sum == expected => {}
        Some(Ok(sum)) if sum == job.sha256 => {
            return failed("The installer is not the one the release is signed for.".into());
        }
        Some(Ok(_)) => return failed("The installer was changed after it was checked.".into()),
        _ => return failed("The downloaded installer could not be read.".into()),
    }
    match run(&job.installer, log) {
        Ok(code) => outcome_of(code),
        Err(e) => failed(format!("The installer could not be started: {e}")),
    }
}

/// Windows' installer, with its progress bar and no questions of its own. It
/// asks for an administrator's permission itself.
fn run_installer(installer: &Path, log: &Path) -> std::io::Result<Option<i32>> {
    let status = quiet(crate::system::system_program("msiexec.exe"))
        .arg("/i")
        .arg(installer)
        .args(["/passive", "/norestart", "/l*v"])
        .arg(log)
        .status()?;
    Ok(status.code())
}

/// Wait for the process `pid` to end. False if it is still there after
/// [`CLOSING`].
fn wait_until_gone(pid: u32) -> bool {
    let started = Instant::now();
    loop {
        // If Windows cannot be asked, the installer will find out.
        match processes() {
            Ok(found) if found.iter().any(|(id, _)| *id == pid) => {}
            _ => return true,
        }
        if started.elapsed() > CLOSING {
            return false;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// The helper's whole work.
pub fn run_helper(job_file: &Path) {
    let (Some(job), Some(folder)) = (read::<Job>(job_file), job_file.parent()) else {
        return;
    };
    // An app that does not close is left alone: nothing is installed.
    if !wait_until_gone(job.pid) {
        return;
    }
    let log = folder.join(LOG);
    let outcome = install(
        &job,
        &log,
        others_running,
        |version| download::signed_checksum(version).map_err(|p| p.text),
        run_installer,
    );
    let report = folder.join(REPORT);
    let told = write(
        &report,
        &Report {
            version: job.version,
            outcome,
            log,
        },
    );
    let mut again = Command::new(&job.app);
    if let Some(home) = job.app.parent() {
        again.current_dir(home);
    }
    if told.is_ok() {
        again.arg(AFTER).arg(&report);
    }
    // The installer has said its piece already, and there is no window to say more in.
    let _ = again.spawn();
}

/// Whether `folder` is one made for an update.
fn is_update_folder(folder: &Path) -> bool {
    folder
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with(download::FOLDER))
        && folder
            .parent()
            .is_some_and(|p| path_eq(p, &std::env::temp_dir()))
}

/// Read the report the helper left, once. The update's files are deleted a
/// little later, when the helper has ended; the log is kept unless all went
/// well.
pub fn take_report(path: &Path) -> Option<Report> {
    let report: Report = read(path)?;
    let _ = std::fs::remove_file(path);
    if let Some(folder) = path.parent().filter(|f| is_update_folder(f)) {
        let (folder, well) = (folder.to_path_buf(), report.outcome == Outcome::Installed);
        std::thread::spawn(move || {
            for _ in 0..10 {
                std::thread::sleep(Duration::from_secs(1));
                if well {
                    download::discard(&folder);
                    if !folder.exists() {
                        break;
                    }
                } else {
                    let helper = folder.join(HELPER);
                    let _ = std::fs::remove_file(folder.join(JOB));
                    if let Ok(entries) = std::fs::read_dir(&folder) {
                        for entry in entries.flatten() {
                            if entry.path().extension().is_some_and(|e| e == "msi") {
                                let _ = std::fs::remove_file(entry.path());
                            }
                        }
                    }
                    if std::fs::remove_file(&helper).is_ok() || !helper.exists() {
                        break;
                    }
                }
            }
        });
    }
    Some(report)
}

/// Delete what earlier updates left in the temporary files, once it is old
/// enough that no update can still be using it.
pub fn tidy() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| SystemTime::now().duration_since(at).ok())
            .is_some_and(|age| age > STALE);
        let path = entry.path();
        if old && is_update_folder(&path) && entry.file_type().is_ok_and(|t| t.is_dir()) {
            download::discard(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(dir: &Path) -> Job {
        std::fs::create_dir_all(dir).unwrap();
        let installer = dir.join("Osrung-9.0.0-x64.msi");
        std::fs::write(&installer, b"installer").unwrap();
        Job {
            version: "9.0.0".into(),
            sha256: download::sha256_of(&b"installer"[..]).unwrap(),
            installer,
            app: dir.join(PROGRAM),
            pid: 1,
        }
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("osrung-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn only_the_installed_program_is_updated() {
        // As the installer writes it, with the backslash at the end.
        let folder = Path::new("D:\\Apps\\Osrung\\");
        assert!(is_installed(
            Path::new(r"D:\Apps\Osrung\osrung.exe"),
            folder
        ));
        for elsewhere in [
            r"C:\Program Files\Osrung\osrung.exe",
            r"D:\Apps\Osrung-portable\osrung.exe",
            r"D:\src\Osrung\target\release\osrung.exe",
        ] {
            assert!(!is_installed(Path::new(elsewhere), folder), "{elsewhere}");
        }
        // The tests are a development copy.
        assert!(!installed_here());
    }

    #[test]
    fn windows_is_asked_what_is_running() {
        let ours = std::process::id();
        let running = processes().unwrap();
        assert!(running.iter().any(|(id, _)| *id == ours));
        assert!(
            !running
                .iter()
                .any(|(_, name)| name.eq_ignore_ascii_case("no-such-program.exe"))
        );
    }

    #[test]
    fn the_installers_answer_is_understood() {
        assert_eq!(outcome_of(Some(0)), Outcome::Installed);
        assert_eq!(outcome_of(Some(3010)), Outcome::RestartNeeded);
        assert_eq!(outcome_of(Some(1602)), Outcome::Cancelled);
        for (code, why) in [(Some(1618), "something else"), (Some(1603), "1603")] {
            match outcome_of(code) {
                Outcome::Failed(said) => assert!(said.contains(why), "{said}"),
                other => panic!("{code:?}: {other:?}"),
            }
        }
    }

    #[test]
    fn the_installer_runs_only_if_it_is_the_one_checked_and_nothing_else_is_running() {
        let dir = scratch("install");
        let job = job(&dir);
        let log = dir.join(LOG);
        let ran = std::cell::Cell::new(0);
        let run = |installer: &Path, _: &Path| {
            ran.set(ran.get() + 1);
            // It cannot be written to while it is being installed.
            assert!(std::fs::write(installer, b"another").is_err());
            Ok(Some(0))
        };
        let signed = |_: &str| Ok(job.sha256.clone());
        assert_eq!(
            install(&job, &log, || Ok(false), signed, run),
            Outcome::Installed
        );
        assert_eq!(ran.get(), 1);
        let never = |_: &Path, _: &Path| -> std::io::Result<Option<i32>> { panic!("run") };
        assert!(matches!(
            install(&job, &log, || Ok(true), signed, never),
            Outcome::Failed(why) if why.contains("Another copy")
        ));
        std::fs::write(&job.installer, b"another").unwrap();
        assert!(matches!(
            install(&job, &log, || Ok(false), signed, never),
            Outcome::Failed(why) if why.contains("changed")
        ));
        std::fs::remove_file(&job.installer).unwrap();
        assert!(matches!(
            install(&job, &log, || Ok(false), signed, never),
            Outcome::Failed(why) if why.contains("could not be read")
        ));
        // The job file can be written by anyone running as the user, so a checksum in it that
        // the signed one does not bear out is not enough.
        std::fs::write(&job.installer, b"installer").unwrap();
        let other = |_: &str| Ok("0".repeat(64));
        assert!(matches!(
            install(&job, &log, || Ok(false), other, never),
            Outcome::Failed(why) if why.contains("signed for")
        ));
        let offline = |_: &str| Err("offline".to_string());
        assert!(matches!(
            install(&job, &log, || Ok(false), offline, never),
            Outcome::Failed(why) if why.contains("offline")
        ));
        let bad = Job {
            version: "../../x".into(),
            ..job.clone()
        };
        assert!(matches!(
            install(&bad, &log, || Ok(false), signed, never),
            Outcome::Failed(why) if why.contains("version")
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_job_and_the_report_survive_their_files_and_a_report_is_read_once() {
        let dir = scratch("report");
        let job = job(&dir);
        let file = dir.join(JOB);
        write(&file, &job).unwrap();
        assert_eq!(read::<Job>(&file), Some(job.clone()));
        let report = Report {
            version: job.version,
            outcome: Outcome::Failed("why".into()),
            log: dir.join(LOG),
        };
        let file = dir.join(REPORT);
        write(&file, &report).unwrap();
        assert_eq!(take_report(&file), Some(report));
        assert_eq!(take_report(&file), None);
        // A folder not made for an update is not tidied.
        assert!(!is_update_folder(&dir) && job.installer.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
