# Whisker: technical reference

[Back to the README](../README.md)

Whisker is the text and code editor of [Lapin UX](https://github.com/znraznra/lapin-ux). The package and the program are named `whisker`. The app ID is `dev.lapinux.Whisker`.

Whisker began in Lapin UX as Notes (`znraznra/lapin-ux#224`). It moved to this repository with its history. Everything is local. Nothing goes over the network. Whisker follows the light or dark theme of the user.

## Shared code

Two crates come from Lapin UX. `Cargo.toml` pins both to one commit.

- `lapin-ux-core` has the crash log.
- `lapin-ux-ui` has `title_bar`, `nav_item` and the `a11y` helpers.

The menu bar is in `src/menu_bar.rs` (`menu_bar` and `MenuItem`). It was written for this editor, so it stays here. It has shortcuts and names for screen readers.

The package build (`packaging/arch/PKGBUILD`) applies the Lapin UX library patches. The patches are for screen readers, text contrast and drag and drop. They come from the same commit as the crates. The build applies them in a private cargo home. A plain `cargo build` uses the libraries as they are published.

## What it does

### Tabs and windows

- A tab has a close button and an unsaved dot. Middle-click closes a tab. The Window menu moves a tab left or right.
- You can open more than one window (File > New window).
- Unsaved and untitled tabs come back after a restart. Only one window owns the session (`session.lock`). Other windows start blank.
- An untitled tab closes without a "save changes?" question.
- To reorder tabs, drag them along the tab strip.
- To open files, drop them from the file manager onto the window. This uses `text/uri-list` through `dnd_destination` of libcosmic.

### Display

- Line numbers, current line, word wrap, whitespace marks, line end marks, zoom, folding and bracket matching.
- The status bar shows the line, the column, the selection and the length. It also shows the line ending, the encoding, the language and the insert or overwrite mode.

### Search

Find, Replace, Find in Files and Go to line. You can use regular expressions, match case and whole word. Whisker counts the matches, marks all of them and searches as you type.

### Encodings and line endings

- Whisker reads UTF-8 with or without BOM, UTF-16 LE and BE, and legacy code pages. It detects the encoding when it opens a file. You can convert it.
- Line endings are LF, CRLF and CR. You can convert them.
- The Encoding menu has every encoding that Whisker knows. It also has "Reopen with" for a file that was read in the wrong encoding.
- The Language menu has every syntax. Long menus scroll.

### Editing

- Syntax colours depend on the file extension. You can change them in the Language menu.
- Auto-close, auto-indent, tab or space settings and comment toggle.
- Line operations: duplicate, delete, move, join, split, sort, remove duplicates, trim and change case.

### Print and PDF

- Print (Ctrl+P) and Save as PDF are in the File menu.
- `print.rs` writes the text as an A4 PDF. The PDF has a fixed-width font. It expands tabs and wraps long lines. The footer has the file name and the page number.
- Print sends the PDF to the chosen printer with `lp`. The list of printers comes from `lpstat`. You can set 1 to 99 copies.
- If the computer has no print system, the print panel still offers Save as PDF.
- The built-in PDF font has only Western European letters. Other scripts print as `?`.

### Files and permissions

- Whisker opens read-only files. It reloads a file when another program changes it.
- Save as administrator uses `pkexec`. It writes through a private temporary file.

## Files

Whisker keeps three files in `~/.config/dev.lapinux.Whisker`:

- `settings.json`
- `session.json`
- `session.lock`

The session file has the text of the user. Uninstalling never deletes it.

Whisker does not share anything that it writes with other apps or desktops. For this reason, Whisker needs no entry in `items()` in `tools/lapin-ux-uninstall` of Lapin UX.

## Default editor

This package does not make Whisker the default editor anywhere.

Lapin UX ships `/etc/xdg/lapinux-mimeapps.list`. This is a mime list for one desktop. The system reads it only when `XDG_CURRENT_DESKTOP` contains `LapinUX`. The list names Whisker for text files.

`~/.config/mimeapps.list` always has priority over this list. Other desktops never read it.

## Accessibility

Menus, tabs and buttons have names. They are in named groups. The text area is a custom widget. Screen readers cannot read it yet.

## Also in this release

- **Function list** (Search > Function list, Ctrl+Alt+L). `outline.rs` finds the definitions for each language. Click a definition to go to its line.
- **Word completion** (Search > Complete word, Ctrl+Space). A strip shows words from the file and keywords of the language. Click a word to replace the word before the caret.
- **Compare with next tab.** `diff.rs` marks added, removed and changed lines in the gutter of both tabs. Clear comparison removes the marks.
- **Hex dump.** "Hex dump in new tab" and "Hex dump back to text" use `hex.rs`. The size limit is 8 MB.
- **Colour scheme** (Settings menu). `Settings::scheme` holds the name of one of the built-in themes of syntect (`lang::scheme_names()`). If the name is empty, Whisker follows the light or dark theme. If the name is not known, Whisker also follows the light or dark theme. The editor uses the background and the foreground of the scheme. The gutter is the background mixed 6% toward the foreground.
- **Right-click menu** in the editor. It has Undo, Redo, Cut, Copy, Paste and Select all. The code is `CtxAction` in `main.rs`, and it uses `context_menu` of libcosmic.
- **"+" button** at the end of the tab strip. It opens a new tab. The icon is `list-add-symbolic` from the icon theme of the desktop.

## Pictures in the documentation

The pictures in `docs/images` come from `tools/screenshots.sh`. The script starts Whisker in a headless gamescope session. It uses a private HOME and a private config folder, so it does not read or change your own settings. Build a release version first (`cargo build --release`). Then run the script from the repository folder.

## Not in this release

- Split view
- Macros
- Run commands
- A results panel for Find in Files (only a basic list exists)
- A style configurator

To print scripts other than Western European ones, Whisker needs an embedded font.
