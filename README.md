# Osrung

A small Windows app to install, update, choose and remove the
[CodeGator](https://github.com/CodeGator) screen savers.

![Osrung's window](docs/images/window.png)

## What it does

- Lists every CodeGator screen saver with a preview picture, and shows which
  are installed, out of date or in use. Dark pictures are brightened so they
  can be made out.
- Installs, updates and uninstalls them with Windows Installer. **Update all**
  asks for administrator approval once.
- Chooses which one is your screen saver, previews it, and opens its settings.
- Opens Windows' Screen Saver Settings.
- Shows them as panels or as a list.
- Has a menu, a toolbar and a status bar; the status bar counts what is
  installed and names the screen saver in use. **F5** refreshes.
- Has a user guide built in: **Help > User guide**, or **F1**.
- Shows its version, contributors, license and the licenses of the components it
  is built with, under **About**.

## Requirements

Windows on x64. Installing, updating and uninstalling need administrator
approval, because screen savers are installed into System32.

## Install

Download `Osrung-<version>-x64.msi` from the
[latest release](https://github.com/CodeGator/Osrung/releases/latest). It
installs into Program Files and adds a Start menu shortcut. There is also a
portable zip, which needs no installing.

## Build and run

With [Rust](https://rustup.rs) 1.100 or later:

```powershell
cargo build --release
```

The app is `target\release\osrung.exe`, a single self-contained file.
It is not code-signed, so Windows may call its publisher unknown.

Run the tests with `cargo test`. `tools\build-installer.ps1` builds the
installer, and needs the WiX Toolset v5.

## How screen savers are found

A repository under `github.com/codegator` is listed when:

- its name ends in `ScreenSaver`, and it is not a fork,
- it has a release with an asset ending in `x64.msi`,
- and GitHub reports that asset's SHA-256 checksum.

The preview is the first `docs/images/*.png` in the repository's README, other
than `settings.png`.

Each download is checked against its checksum before it is run. That catches a
damaged download, but not a release that was replaced by someone with access to
the repository.

The list is kept for six hours in `%LOCALAPPDATA%\Osrung`, and **Refresh**
fetches it again. GitHub allows 60 requests an hour without signing in, and one
refresh uses about one for each screen saver.

## License

[MIT](LICENSE)
