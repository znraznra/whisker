# Whisker: technical reference

[Back to the README](../README.md)

Whisker (package and program `whisker`, app ID `dev.lapinux.Whisker`) is the
text and code editor of [Lapin UX](https://github.com/znraznra/lapin-ux). It
began there as Notes (`znraznra/lapin-ux#224`) and moved here with its history. Everything is local; nothing goes over the network.
It follows the user's light or dark theme.

## Shared code

`lapin-ux-core` (crash log) and `lapin-ux-ui` (`title_bar`, `nav_item`, the
`a11y` helpers) come from Lapin UX, both pinned to one commit in `Cargo.toml`.
The menu bar (`src/menu_bar.rs`: `menu_bar`, `MenuItem`, with shortcuts and
screen reader names) was written for this editor and lives here.

The package build (`packaging/arch/PKGBUILD`) applies Lapin UX's library
patches (screen readers, text contrast, drag and drop) from that same commit in
a private cargo home. A plain `cargo build` uses the libraries as published.

## What it does

- Tabs with a close button, middle-click close and an unsaved dot. Window menu
  moves a tab left or right. Multiple windows (File > New window).
- Session restore: unsaved and untitled tabs come back after a restart. Only one
  window owns the session (`session.lock`); other windows start blank. Untitled
  tabs close without a "save changes?" prompt.
- Display: line numbers, current line, word wrap, whitespace and line end
  marks, zoom, folding, bracket matching.
- Status bar: line, column, selection, length, line ending, encoding, language,
  insert or overwrite.
- Search: Find, Replace, Find in Files, Go to line, regex, match case, whole
  word, count, mark all, incremental.
- Encodings: UTF-8 with or without BOM, UTF-16 LE/BE and legacy code pages
  (detected on open, convertible). Line endings LF, CRLF, CR, with convert.
- Syntax colours by extension (Language menu), auto-close, auto-indent,
  tab or space settings, comment toggle, line operations (duplicate, delete,
  move, join, split, sort, remove duplicates, trim, case).
- Every encoding Whisker knows is in the Encoding menu (convert, and "Reopen
  with" for a file that was read wrongly) and every syntax in the Language
  menu. Long menus scroll.
- Dropping files from the file manager onto the window opens them
  (`text/uri-list` through libcosmic's `dnd_destination`). Tabs can be dragged
  along the strip to reorder them.
- Print (Ctrl+P) and Save as PDF, both from File. The text becomes an A4 PDF
  written by `print.rs` (fixed-width font, tabs expanded, long lines wrapped,
  file name and page number in the footer). Print sends it to the chosen
  printer with `lp` (printers from `lpstat`, copies 1 to 99); with no print
  system the panel still offers Save as PDF. The built-in PDF font only has
  Western European letters, so other scripts print as `?`.
- Read-only files, reload on external change, "Save as administrator"
  (`pkexec`, through a private temporary file).

## Files

`~/.config/dev.lapinux.Whisker/settings.json`, `session.json`, `session.lock`.
The session file holds the user's own text, so uninstalling never deletes it.
Nothing Whisker writes is shared with other apps or desktops, so nothing needs
an entry in `items()` in Lapin UX's `tools/lapin-ux-uninstall`.

## Default editor

This package makes Whisker the default editor nowhere. Lapin UX ships
`/etc/xdg/lapinux-mimeapps.list`, a desktop-specific mime list read only when
`XDG_CURRENT_DESKTOP` contains `LapinUX`, which names Whisker for text files.
`~/.config/mimeapps.list` always wins over it, and other desktops never read it.

## Accessibility

Menus, tabs and buttons have names and sit in named groups. The text area is a
custom widget and is not exposed to screen readers yet.

## Also in this release

- Function list (Search > Function list, Ctrl+Alt+L): definitions found per
  language by `outline.rs`; clicking one jumps to its line.
- Word completion (Search > Complete word, Ctrl+Space): a strip of words from
  the file and the language's keywords; clicking one replaces the word before
  the caret.
- Compare with next tab: `diff.rs` marks added, removed and changed lines in
  the gutter of both tabs; Clear comparison removes the marks.
- Hex dump in new tab and Hex dump back to text, via `hex.rs` (8 MB limit).
- Colour scheme (Settings menu): `Settings::scheme` holds the name of one of
  syntect's built-in themes (`lang::scheme_names()`); empty follows light and
  dark. The editor takes the scheme's background and foreground, and the gutter
  is the background mixed 6% toward the foreground. Unknown names fall back to
  light and dark.
- Right-click menu in the editor: Undo, Redo, Cut, Copy, Paste, Select all
  (`CtxAction` in `main.rs`, libcosmic's `context_menu`).
- A "+" button at the end of the tab strip opens a new tab (icon
  `list-add-symbolic`, from the desktop's icon theme).

## Not in this release

Split view, macros, run commands, a results panel for Find in Files beyond the
basic list, a style configurator. Printing other scripts than Western European
ones needs an embedded font.
