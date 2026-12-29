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
7. Open Settings > Preferences and choose a colour scheme from the list. The preview changes. In a file, the text, the background and the line numbers change at once. Whisker keeps the scheme after a restart. "Follow light and dark" returns to the choice of the system. Switch the system between light and dark. The editor changes with it.
8. Right-click in the editor. Undo, Redo, Cut, Copy, Paste and Select all work. The menu closes when you click elsewhere. Click the "+" at the end of the tab strip. A new tab opens and the icon shows.
9. Open each menu and each submenu. The entries fill the panel, with no empty strip at the left unless an entry has a tick. A long panel scrolls. Each panel stays on the screen. Use View > Indentation, Edit > Line endings, Edit > Read-only, Edit > Multiple carets and Encoding > Reopen with encoding. Each entry does what its name says.
10. Press Ctrl+,. Preferences opens as a tab after the file tabs. The taskbar shows only one Whisker window. Type some text and press Ctrl+Z: the files do not change. The menu entries that need a file are grey. Ctrl+Tab goes to Preferences and past it. Ctrl+W, a middle-click and the close button each close the tab. Open a file while Preferences is in front: the file comes to the front.
11. In Preferences > Appearance, choose a font from the list. Only monospace fonts are in the list. Select the colour of Strings: the picker opens as a pop-up. Pick a colour and select Done. Open it again: Cancel and Esc go back to the colour from before. A click outside closes it and keeps the colour. Then type a hex code, for example `#3a7bd5`. The editor changes each time. Reset returns to the colour of the scheme.
12. Turn on View > Show > Minimap. A strip shows at the right edge of the editor. Click in it: the editor goes to that place. Make the window very narrow: the strip goes away.
13. Open Help > Keyboard shortcuts. Search for a command. Change its keys and save. The new keys work, the old keys do not, and the menu shows the new keys. Choose keys that another command has: the page tells you. Remove a shortcut. Use Reset and Reset all. The keys stay after a restart.
14. Look at the app menu, the taskbar, the title bar and Help > About Whisker. Each one shows the Whisker logo. In About Whisker, make the window small: the text scrolls and the Close button stays visible. Esc closes it.
15. Select Help > Check for updates. The Updates page shows the result. Disconnect the network and check again: the page tells you that the check failed. If there is a newer release, the button opens its page in the browser.
16. Make the window small, then large, then maximize it. Try each display scale that you use. The menu titles go to a second row when they do not fit. Open many tabs: the front tab and "+" stay in view. Preferences puts its page list above the settings in a narrow window. The colour picker, the menus and About stay in the window.

## Pictures

To make the pictures in `docs/images` again, run `tools/screenshots.sh`. Look at each new picture before you commit it.
