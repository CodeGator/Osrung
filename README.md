# Osrung

Osrung is a manager for the [CodeGator](https://github.com/CodeGator) screen savers, a desktop
application for Windows. See every one of them, install the ones you like, keep them up to date and
choose which one runs, all from one window.

<p align="center">
  <a href="https://github.com/CodeGator/Osrung/actions/workflows/check.yml?query=branch%3Amain"><img alt="Check status" src="https://img.shields.io/github/actions/workflow/status/CodeGator/Osrung/check.yml?branch=main&style=flat-square&labelColor=16222c&label=check&logo=github&logoColor=white"></a>
  <a href="https://github.com/CodeGator/Osrung/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/CodeGator/Osrung?style=flat-square&labelColor=16222c&label=release&color=fad21e"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-fad21e?style=flat-square&labelColor=16222c"></a>
  <br>
  <img alt="Runs on Windows x64" src="https://img.shields.io/badge/runs%20on-Windows%20x64-fad21e?style=flat-square&labelColor=16222c">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-fad21e?style=flat-square&labelColor=16222c&logo=rust&logoColor=white">
  <a href="CONTRIBUTING.md"><img alt="Pull requests are welcome" src="https://img.shields.io/badge/pull%20requests-welcome-fad21e?style=flat-square&labelColor=16222c"></a>
</p>

<p align="center">
  <a href="https://github.com/CodeGator/Osrung/releases/latest"><img alt="Download Osrung for Windows" height="40" src="https://img.shields.io/badge/Download%20for%20Windows-16222c?style=for-the-badge"></a>
</p>

![The screen savers as panels, each with a preview picture and its buttons](docs/images/window.png)

## Features

- **See every screen saver** CodeGator has published, each with a preview picture, as panels or as
  a list. Dark pictures are brightened so they can be made out. Show only the installed ones, the
  ones not installed, or those with an update waiting.
- **Install, update and uninstall** them with a click. **Update all** asks for administrator
  approval only once.
- **Choose your screen saver**, preview it full screen and open its settings.
- **Know where you stand:** the status bar counts what is installed and what has updates, and names
  the screen saver in use.
- **Keep Osrung itself up to date:** **Help > Check for updates** finds a newer version, and an
  installed copy can install it for you.
- **Read the user guide** in the app, under **Help > User guide** or with **F1**.

Osrung runs on Windows x64. Installing, updating and uninstalling need administrator approval,
because screen savers are installed into System32. Osrung is not code-signed, so Windows may call
its publisher unknown. The download is an installer (`.msi`); there is also a portable zip.

## Screenshots

**The same screen savers as a list**

![The screen savers as a list, one to a row](docs/images/list.png)

**The built-in user guide**

![The user guide open, with its contents at the left](docs/images/guide.png)

## Feedback and contributing

The most useful help is to try Osrung on your own computer and report what goes wrong on the
[Issues page](https://github.com/CodeGator/Osrung/issues), with the message from the status bar when there is one. Pull requests are
welcome too: please read [how to contribute](CONTRIBUTING.md) first.

## Development

Osrung is written in Rust. To build it, see the [development notes](docs/development.md).

## License

Copyright © 2026 CodeGator. Osrung is free software under the [MIT License](LICENSE), without any
warranty.
