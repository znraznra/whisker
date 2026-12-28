<h1 align="center">Whisker</h1>

<p align="center">
  <b>A text and code editor that stays on your computer.</b><br>
  The editor of <a href="https://github.com/znraznra/lapin-ux">Lapin UX</a>, a desktop you already know how to use.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue"></a>
  <img alt="Status: preview" src="https://img.shields.io/badge/status-preview-orange">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-b7410e">
  <img alt="Platform: Arch Linux" src="https://img.shields.io/badge/platform-Arch%20Linux-1793d1">
  <a href="https://raw.githubusercontent.com/znraznra/whisker/badges/coderabbit.json" title="The number of CodeRabbit reviews, as text"><img alt="Reviewed by CodeRabbit. The link opens the current number of reviews as text." src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fznraznra%2Fwhisker%2Fbadges%2Fcoderabbit.json"></a>
</p>

Whisker opens plain text and code in tabs, remembers what you left open (unsaved text included), and has the usual menus and shortcuts. Nothing goes over the network. It lives in its own repository so it can be updated apart from the rest of Lapin UX, and Lapin UX's `install.sh` installs it for you.

> **Preview.** Everything below is built and has unit tests, but the window itself still needs a check on real hardware: printing, file dialogs, drag and drop and Save as administrator. See the [test checklist](TESTING.md).

## Features

- **Tabs and windows.** Unsaved dot, middle-click to close, drag to reorder, several windows. Unsaved and untitled tabs come back after a restart.
- **Find and replace.** Regular expressions, match case, whole word, mark all, Find in Files, Go to line.
- **Encodings and line endings.** UTF-8 with or without BOM, UTF-16 and legacy code pages, detected on open and convertible. LF, CRLF and CR.
- **Code.** Syntax colours, folding, bracket matching, auto-indent, comment toggle, line operations, multiple carets and column selection, bookmarks, minimap, function list, word completion.
- **Make it yours.** Pick a colour scheme or follow light and dark, set the font, line height and the colour of comments, strings, keywords, numbers, functions and types (Settings, Appearance).
- **Extras.** Compare two tabs, hex dump, print, Save as PDF, Save as administrator.
- **Right-click menu** in the editor (undo, redo, cut, copy, paste, select all) and a "+" button for a new tab.
- Follows the system's light or dark theme.

## Quick start

You need Arch Linux or an Arch-based distribution. Lapin UX installs Whisker on its own. To build it by itself:

```sh
git clone https://github.com/znraznra/whisker.git
cd whisker/packaging/arch
makepkg -si
```

- **Want it gone?** Run `sudo pacman -R whisker`. Your settings and session stay in `~/.config/dev.lapinux.Whisker`.
- **Something broke?** The [test checklist](TESTING.md) says what to check, then [open an issue](https://github.com/znraznra/whisker/issues/new/choose).

## Keyboard shortcuts

| Key | What happens |
|---|---|
| Ctrl + N | New tab |
| Ctrl + O / S | Open / save |
| Ctrl + F / H | Find / replace |
| Ctrl + G | Go to line |
| Ctrl + P | Print |
| Ctrl + Space | Complete word |
| Ctrl + Alt + L | Function list |

The full list is under Help > Keyboard shortcuts.

## Building for development

```sh
cargo build
cargo test
```

A plain `cargo build` uses the libraries as published. The package build also applies Lapin UX's patches (screen readers, text contrast, drag and drop) inside a private cargo home, so test those through `makepkg`. The title bar, list styles and crash log come from `lapin-ux-ui` and `lapin-ux-core`, pinned to one Lapin UX commit in `Cargo.toml`.

## Documentation

| | |
|---|---|
| [Technical reference](docs/TECHNICAL.md) | How the editor is built |
| [Work log](docs/WORKLOG.md) | The days it was worked on |
| [Testing](TESTING.md) | How to check a change before a pull request |
| [Credits](CREDITS.md) | Third-party parts and trademarks |
| [Contributing](CONTRIBUTING.md) | How to help, and the [Code of Conduct](CODE_OF_CONDUCT.md) |

## License

Copyright © 2026 Znra. Whisker is released under GPL-3.0-only, the same licence as the Lapin UX crates it builds on. The full text is in [LICENSE](LICENSE). Third-party parts keep their own licences, listed in [CREDITS.md](CREDITS.md).

Whisker is an independent project, not affiliated with or endorsed by Microsoft. It ships no Microsoft logos, artwork or proprietary fonts.
