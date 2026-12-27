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
| `src/system.rs` | What is installed, the chosen screen saver, Windows Installer and where Windows keeps things |
| `src/http.rs` | The settings every request has in common |
| `src/batch.rs` | Updating several with one administrator approval |
| `src/guide.rs` | The user guide |
| `src/about.rs` | The About box |
| `src/brighten.rs` | Brightening dark preview pictures |
| `src/view.rs` | Panels or list, remembered between runs |
| `src/fonts.rs` | The fonts and icons |
| `build.rs` | Collects the license notices shown in the About box, and embeds the icon in the program |
| `tools/make-icon.py` | Draws the icon (`assets/icon.png`, `assets/osrung.ico`); run it after changing the design |

## How screen savers are found

A repository under `github.com/codegator` is listed when:

- its name ends in `ScreenSaver`, and it is not a fork,
- it has a release with an asset ending in `x64.msi`,
- and GitHub reports that asset's SHA-256 checksum.

The preview is the first `docs/images/*.png` in the repository's README, other than
`settings.png`.

Each download is checked against its checksum before it is run. That catches a damaged download,
but not a release that was replaced by someone with access to the repository.

Nothing in the list is believed until it has the shape GitHub gives it (`Saver::is_sound`): names
and versions that are safe in a file name, and addresses that lead to `github.com/CodeGator`
(downloads may be redirected only to GitHub's own hosts). The cached list is checked the same way,
because the user can edit it. The copy of Osrung that **Update all** starts as administrator does
not take its checksums from its command line either: it asks GitHub for each release's checksum.

In the same way, the helper that installs an update of Osrung itself does not believe the checksum
in its job file (which anyone running as the user can write): it reads the release's signed
`SHA256SUMS.txt` again and installs only an installer that matches.

The list is kept for six hours in `%LOCALAPPDATA%\CodeGator\Osrung`, and **Refresh** fetches it again.
GitHub allows 60 requests an hour without signing in, and one refresh uses about one for each
screen saver.

## Updates

**Help > Check for updates** asks GitHub for the latest published release. An installed copy (one
whose folder matches the installer's `InstallFolder` registry value) can update itself: it
downloads the installer, `SHA256SUMS.txt` and its signature from the release, accepts them only if
the signature was made with the key in `src/updates/update-key.pub` and the checksum matches, then
starts a copy of itself from the temporary files, which runs the installer once Osrung has closed.

The private key stays with the maintainer, in `~/.minisign/osrung.key`, and signing needs
[minisign](https://jedisct1.github.io/minisign/):

- `powershell -ExecutionPolicy Bypass -File .\tools\sign-release.ps1 -Init` makes the key, once. Commit the public key it writes, and back up
  the private key: without it, installed copies can't be updated.
- `powershell -ExecutionPolicy Bypass -File .\tools\sign-release.ps1` signs the draft of a release before it is published.

| File | What is in it |
|---|---|
| `src/updates.rs` | The window, and asking GitHub for the latest release |
| `src/updates/download.rs` | Downloading the installer and checking it |
| `src/updates/install.rs` | The helper that installs it |

## Releasing

The steps are in [CLAUDE.md](../CLAUDE.md), under "Release to GitHub".
