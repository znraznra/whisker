# Testing Whisker

## Before a pull request

Run these commands:

```sh
cargo build
cargo test --locked
shellcheck -S warning -s bash -e SC2034,SC2154,SC2164 packaging/arch/PKGBUILD
```

Only the package build applies the Lapin UX library patches. Build the package if your change touches text rendering, screen readers or drag and drop:

```sh
cd packaging/arch && makepkg -f
```

## On a real desktop

A build cannot check these items. Do them by hand.

1. Open Whisker. Type, undo, save and save as. Open a file with CRLF line endings. Open a file in a legacy encoding.
2. Leave unsaved and untitled tabs. Close the window and open it again. The tabs come back.
3. Use Find, Replace, regular expressions, Find in Files and Go to line.
4. Open a file that root owns. Use Save as administrator.
5. Print to a printer. Save as PDF. Drop a file on the window. Drag a tab to a new place. Choose entries far down in the Encoding and Language menus.
6. Do this inside a Lapin UX session: double-click a `.txt` file in the file manager. Whisker opens it. In another desktop, the editor of that desktop still opens the file.
7. Open Settings and choose a colour scheme. The text, the background and the line numbers change at once. Whisker keeps the scheme after a restart. "Follow light/dark" returns to the choice of the system. Switch the system between light and dark. The editor changes with it.
8. Right-click in the editor. Undo, Redo, Cut, Copy, Paste and Select all work. The menu closes when you click elsewhere. Click the "+" at the end of the tab strip. A new tab opens and the icon shows.
9. Open the Encoding, Language and Settings menus. Each menu is 290 px wide. It scrolls when it is long. It stays on the screen.

## Pictures

To make the pictures in `docs/images` again, run `tools/screenshots.sh`. Look at each new picture before you commit it.
