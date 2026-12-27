# Development notes

## Building

With [Rust](https://rustup.rs) 1.100 or later, on Windows:

```powershell
cargo build --release
```

The app is `target\release\osrung.exe`, a single self-contained file. Run the tests with
`cargo test`. `tools\build-installer.ps1` builds the installer, and needs the WiX Toolset v5.

## Layout of the code

| File | What is in it |
|---|---|
| `src/main.rs` | Start-up, and the administrator run that **Update all** uses |
| `src/app.rs` | The window: the screen savers and what their buttons do |
| `src/chrome.rs` | The menu, toolbar and status bar |
| `src/catalog.rs` | What is published on GitHub, and downloading it |
| `src/system.rs` | What is installed, the chosen screen saver and Windows Installer |
| `src/batch.rs` | Updating several with one administrator approval |
| `src/guide.rs` | The user guide |
| `src/about.rs` | The About box |
| `src/brighten.rs` | Brightening dark preview pictures |
| `src/view.rs` | Panels or list, remembered between runs |
| `src/fonts.rs` | The fonts and icons |
| `build.rs` | Collects the license notices shown in the About box |

## How screen savers are found

A repository under `github.com/codegator` is listed when:

- its name ends in `ScreenSaver`, and it is not a fork,
- it has a release with an asset ending in `x64.msi`,
- and GitHub reports that asset's SHA-256 checksum.

The preview is the first `docs/images/*.png` in the repository's README, other than
`settings.png`.

Each download is checked against its checksum before it is run. That catches a damaged download,
but not a release that was replaced by someone with access to the repository.

The list is kept for six hours in `%LOCALAPPDATA%\Osrung`, and **Refresh** fetches it again.
GitHub allows 60 requests an hour without signing in, and one refresh uses about one for each
screen saver.

## Releasing

The steps are in [CLAUDE.md](../CLAUDE.md), under "Release to GitHub".
