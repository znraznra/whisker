<p align="center"><img src="data/dev.lapinux.Whisker.svg" width="128" height="128" alt=""></p>

<h1 align="center">Whisker</h1>

<p align="center">
  <b>A text and code editor that stays on your computer.</b><br>
  The editor of <a href="https://github.com/znraznra/lapin-ux">Lapin UX</a>, a desktop that you already know how to use.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue"></a>
  <img alt="Status: preview" src="https://img.shields.io/badge/status-preview-orange">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built%20with-Rust-b7410e">
  <img alt="Platform: Arch Linux" src="https://img.shields.io/badge/platform-Arch%20Linux-1793d1">
  <a href="https://raw.githubusercontent.com/znraznra/whisker/badges/coderabbit.json" title="The number of CodeRabbit reviews, as text"><img alt="Reviewed by CodeRabbit. The link opens the current number of reviews as text." src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2Fznraznra%2Fwhisker%2Fbadges%2Fcoderabbit.json"></a>
</p>

<p align="center">
  <img alt="Whisker with a Rust file open in the light theme. Three tabs are open. Line numbers, syntax colours and a status bar are visible." src="docs/images/editor-light.png" width="760">
</p>

Whisker opens plain text and code in tabs. It has the usual menus and shortcuts. It remembers the tabs that you leave open, and this includes unsaved text. Your files stay on your computer. Whisker uses the network only to check for a new release, and only when you ask for it or turn it on.

Whisker has its own repository, so you can update it separately from the rest of Lapin UX. The `install.sh` script of Lapin UX installs it for you.

> **Preview.** All features in this list are built and have unit tests. The window itself must still be checked on real hardware. This includes printing, file dialogs, drag and drop and Save as administrator. Use the [test checklist](TESTING.md).

## Gallery

<table>
  <tr>
    <td width="50%"><img alt="The editor in the dark theme, with a Rust file open." src="docs/images/editor-dark.png"><br><sub><b>Dark theme.</b> Whisker follows the light or dark choice of the system.</sub></td>
    <td width="50%"><img alt="The Find bar is open and the word 'word' is marked in seven places in the text." src="docs/images/find-and-mark.png"><br><sub><b>Find.</b> The bar shows the number of matches and marks each one in the text.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img alt="The right-click menu of the editor, with Undo, Redo, Cut, Copy, Paste and Select all." src="docs/images/right-click-menu.png"><br><sub><b>Right-click menu.</b> It has Undo, Redo, Cut, Copy, Paste and Select all.</sub></td>
    <td width="50%"><img alt="The editor with the base16 Ocean dark colour scheme." src="docs/images/scheme-ocean.png"><br><sub><b>Colour scheme:</b> base16 Ocean (dark).</sub></td>
  </tr>
  <tr>
    <td width="50%"><img alt="The editor with the Solarized light colour scheme and a cream background." src="docs/images/scheme-solarized-light.png"><br><sub><b>Colour scheme:</b> Solarized (light).</sub></td>
    <td width="50%"></td>
  </tr>
</table>

These pictures are made without a visible window. Run `tools/screenshots.sh` to make them again.

## Features

- **Tabs and windows.** A dot shows unsaved text. Middle-click closes a tab. Drag a tab to move it. You can open more than one window. Unsaved and untitled tabs come back after a restart.
- **Find and replace.** Use regular expressions, match case, whole word and mark all. Find in Files and Go to line are also available.
- **Encodings and line endings.** Whisker reads UTF-8 with or without BOM, UTF-16 and legacy code pages. It detects the encoding when it opens a file. You can convert it. Line endings are LF, CRLF and CR.
- **Code.** Syntax colours, folding, bracket matching, auto-indent, comment toggle, line operations, multiple carets, column selection, bookmarks, minimap, function list and word completion.
- **Your own look.** Pick a colour scheme from a list and see a preview, or follow the light or dark theme of the system. Pick one of the monospace fonts on your computer. Set the line height. Set the colour of comments, strings, keywords, numbers, functions and types with a colour picker or a hex code. Use Settings > Preferences.
- **Your own shortcuts.** See all the shortcuts, search them, change them and reset them. Use Help > Keyboard shortcuts.
- **Updates.** Help > Check for updates asks GitHub for the newest release. Whisker can also check at each start. This is off until you turn it on. Whisker does not install the update.
- **Extras.** Compare two tabs, hex dump, print, Save as PDF and Save as administrator.
- **Right-click menu** in the editor, and a "+" button for a new tab.

## Quick start

You need Arch Linux or an Arch-based distribution. Lapin UX installs Whisker for you. To build Whisker by itself, do this:

```sh
git clone https://github.com/znraznra/whisker.git
cd whisker/packaging/arch
makepkg -si
```

- **Remove Whisker.** Run `sudo pacman -R whisker`. Your settings and session stay in `~/.config/dev.lapinux.Whisker`.
- **Something is wrong.** Read the [test checklist](TESTING.md). Then [open an issue](https://github.com/znraznra/whisker/issues/new/choose).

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

These are the default keys. To see the full list or to change the keys, open Help > Keyboard shortcuts.

## Building for development

```sh
cargo build
cargo test
```

A plain `cargo build` uses the libraries as they are published. The package build also applies the Lapin UX patches for screen readers, text contrast and drag and drop. It does this in a private cargo home. To test these parts, use `makepkg`.

The title bar, the list styles and the crash log come from `lapin-ux-ui` and `lapin-ux-core`. `Cargo.toml` pins both crates to one Lapin UX commit.

## Documentation

| | |
|---|---|
| [Technical reference](docs/TECHNICAL.md) | How the editor is built |
| [Work log](docs/WORKLOG.md) | The days when work was done |
| [Testing](TESTING.md) | How to check a change before a pull request |
| [Credits](CREDITS.md) | Third-party parts and trademarks |
| [Contributing](CONTRIBUTING.md) | How to help, and the [Code of Conduct](CODE_OF_CONDUCT.md) |

## License

Copyright © 2026 Znra. Whisker is released under GPL-3.0-only. This is the same licence as the Lapin UX crates that Whisker uses. The full text is in [LICENSE](LICENSE). Third-party parts keep their own licences. [CREDITS.md](CREDITS.md) lists them.

Whisker is an independent project. It is not affiliated with or endorsed by Microsoft. It has no Microsoft logos, artwork or proprietary fonts.
