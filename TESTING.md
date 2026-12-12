# Testing Whisker

## Before a pull request

```sh
cargo build
cargo test --locked
shellcheck -S warning -s bash -e SC2034,SC2154,SC2164 packaging/arch/PKGBUILD
```

For a change that touches text rendering, screen readers or drag and drop, build the package too, since only it applies Lapin UX's library patches:

```sh
cd packaging/arch && makepkg -f
```

## On a real desktop

1. Open Whisker. Type, undo, save, save as. Open a file with CRLF line endings and one in a legacy encoding.
2. Leave unsaved and untitled tabs, close the window, open it again: they come back.
3. Find, Replace, regular expressions, Find in Files, Go to line.
4. Open a file owned by root and use Save as administrator.
5. Print to a printer, and Save as PDF. Drop a file on the window. Drag a tab to a new place. Pick entries far down the Encoding and Language menus.
6. Inside a Lapin UX session, double-click a `.txt` file in the file manager: Whisker opens it. In another desktop, that desktop's own editor still opens it.
