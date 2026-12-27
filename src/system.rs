//! What is on this computer: installed savers, the chosen one, and Windows Installer.

use crate::catalog::Saver;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_SETSCREENSAVEACTIVE, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const DESKTOP: &str = r"Control Panel\Desktop";
const SAVER_VALUE: &str = "SCRNSAVE.EXE";

#[derive(Clone, Debug)]
pub struct Installed {
    pub product_code: String,
    pub version: String,
}

/// The savers Windows Installer knows about, by name.
pub fn installed() -> HashMap<String, Installed> {
    let mut found = HashMap::new();
    let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(UNINSTALL) else {
        return found;
    };
    for code in root.enum_keys().flatten() {
        let Ok(key) = root.open_subkey(&code) else {
            continue;
        };
        let msi: u32 = key.get_value("WindowsInstaller").unwrap_or(0);
        let name: String = key.get_value("DisplayName").unwrap_or_default();
        if msi == 1 && code.starts_with('{') && name.ends_with("ScreenSaver") {
            let version = key.get_value("DisplayVersion").unwrap_or_default();
            let entry = Installed {
                product_code: code,
                version,
            };
            found.insert(name, entry);
        }
    }
    found
}

/// Whether `latest` is a newer version than `have`, comparing number by number.
pub fn is_newer(latest: &str, have: &str) -> bool {
    let numbers = |v: &str| {
        let mut parts: Vec<u64> = v.split('.').map(|p| p.parse().unwrap_or(0)).collect();
        parts.resize(4, 0);
        parts
    };
    numbers(latest) > numbers(have)
}

pub fn saver_file(name: &str) -> PathBuf {
    let windows =
        std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
    windows.join("System32").join(format!("{name}.scr"))
}

#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// The chosen `.scr`, if screen saving is on.
    pub active: Option<PathBuf>,
}

impl Settings {
    pub fn is_active(&self, file: &Path) -> bool {
        // Windows may record a short 8.3 name, which canonicalize expands.
        let full = |p: &Path| {
            std::fs::canonicalize(p)
                .unwrap_or_else(|_| p.to_path_buf())
                .to_string_lossy()
                .to_lowercase()
        };
        self.active
            .as_deref()
            .is_some_and(|a| full(a) == full(file))
    }
}

pub fn settings() -> Settings {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(DESKTOP) else {
        return Settings::default();
    };
    let text = |name: &str| key.get_value::<String, _>(name).unwrap_or_default();
    let file = text(SAVER_VALUE);
    Settings {
        active: (!file.is_empty() && text("ScreenSaveActive") != "0").then(|| file.into()),
    }
}

fn desktop_key() -> io::Result<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(DESKTOP, KEY_SET_VALUE)
}

/// Tells the running session about a changed setting.
fn apply(action: u32, value: u32) -> io::Result<()> {
    // SAFETY: These actions take their value in the second argument and no pointer.
    let ok = unsafe {
        SystemParametersInfoW(
            action,
            value,
            std::ptr::null_mut(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Chooses the saver to run, or none.
pub fn set_active(file: Option<&Path>) -> io::Result<()> {
    let key = desktop_key()?;
    match file {
        Some(file) => key.set_value(SAVER_VALUE, &file.as_os_str())?,
        None => match key.delete_value(SAVER_VALUE) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        },
    }
    apply(SPI_SETSCREENSAVEACTIVE, u32::from(file.is_some()))
}

/// Runs a saver with one of the switches Windows uses: `/s` to show it, `/c` to set it up.
pub fn run_saver(file: &Path, switch: &str) -> io::Result<()> {
    Command::new(file).arg(switch).spawn().map(drop)
}

/// Opens Windows' Screen Saver Settings dialog.
pub fn open_control_panel() -> io::Result<()> {
    let program = saver_file("control").with_file_name("control.exe");
    Command::new(program)
        .arg("desk.cpl,,@screensaver")
        .spawn()
        .map(drop)
}

/// What a Windows Installer exit code means.
/// Why Windows Installer did not do what it was asked.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("Could not start Windows Installer: {0}")]
    Start(#[source] io::Error),
    #[error("{}", explain(*.0))]
    Exit(u32),
}

impl InstallError {
    /// The exit code that tells a waiting window why: the installer's own, else 1.
    pub fn code(&self) -> u32 {
        match self {
            Self::Exit(code) => *code,
            Self::Start(_) => 1,
        }
    }
}

pub fn explain(code: u32) -> String {
    match code {
        1602 => "Cancelled.".into(),
        1618 => "Another installation is running. Try again when it has finished.".into(),
        1619 => "Windows Installer could not open the installer file (code 1619).".into(),
        code => format!("Windows Installer failed with code {code}."),
    }
}

/// Runs Windows Installer. The error is its exit code, when it got as far as having one.
fn msiexec(action: &str, target: &std::ffi::OsStr) -> Result<(), InstallError> {
    let program = saver_file("msiexec").with_file_name("msiexec.exe");
    let status = Command::new(program)
        .arg(action)
        .arg(target)
        .args(["/passive", "/norestart"])
        .status()
        .map_err(InstallError::Start)?;
    match status.code().map(|c| c as u32) {
        // 3010: done, and Windows wants a restart at some point.
        Some(0 | 3010) => Ok(()),
        code => Err(InstallError::Exit(code.unwrap_or(1))),
    }
}

/// The savers that have a newer release than the one installed.
pub fn outdated<'a>(savers: &'a [Saver], installed: &HashMap<String, Installed>) -> Vec<&'a Saver> {
    savers
        .iter()
        .filter(|s| {
            installed
                .get(&s.name)
                .is_some_and(|have| is_newer(&s.version, &have.version))
        })
        .collect()
}

pub fn install(msi: &Path) -> Result<(), InstallError> {
    msiexec("/i", msi.as_os_str())
}

pub fn uninstall(product_code: &str) -> Result<(), InstallError> {
    msiexec("/x", product_code.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_the_installer_failed() {
        assert_eq!(InstallError::Exit(1602).to_string(), "Cancelled.");
        assert_eq!(InstallError::Exit(1602).code(), 1602);
        assert!(InstallError::Exit(1).to_string().contains("code 1"));
        let start = InstallError::Start(io::Error::from(io::ErrorKind::NotFound));
        assert!(
            start
                .to_string()
                .starts_with("Could not start Windows Installer")
        );
        assert_eq!(start.code(), 1);
    }

    #[test]
    fn compares_versions_by_number() {
        assert!(is_newer("0.10.0", "0.9.0"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.3", "0.3.0.0"));
        assert!(!is_newer("0.2.0", "0.3.0"));
    }
}
