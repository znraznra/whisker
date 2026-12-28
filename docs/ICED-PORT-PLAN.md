# Plan: Whisker on iced

[Back to the README](../README.md)

Nothing here is built yet. This is the plan for moving Whisker off libcosmic
onto plain [iced](https://github.com/iced-rs/iced) 0.14, so one binary runs on
Lapin UX, other Linux desktops, Windows and macOS.

## Goal

- One binary, one source tree, on every system. libcosmic, `lapin-ux-ui` and the
  Lapin UX library patches are gone from the build.
- It follows the system's light or dark setting everywhere.
- Inside a Lapin UX session it draws Lapin UX's title bar, tabs and colours.
  Anywhere else it uses the system's own window frame.
- The look matches Leapy and Burrow.
- Screen reader support is dropped for this build. That is a decision, not an
  oversight (see "What we give up").

## What stays the same

Package `whisker`, program `whisker`, app ID `dev.lapinux.Whisker`, and the
settings folder `~/.config/dev.lapinux.Whisker` on Linux. They change only
together with Lapin UX (`CLAUDE.md`), and a toolkit move does not need it.

The toolkit-free modules carry over untouched: `buffer`, `lineops`, `encoding`,
`search`, `diff`, `lang`, `outline`, `hex`, `settings`, `print` and the syntect
colouring.

## Where the pieces come from

| Piece | Source | Notes |
|---|---|---|
| libcosmic API on iced 0.14 | Leapy's `windows/cosmic-shim` (about 2,400 lines) | Works today for Leapy on Windows. Lifted into one shared place so Whisker and Leapy do not drift. |
| Shared widget styles | Leapy's `windows/lapin-ux-ui-shim` | Whisker adds `title_bar` and `nav_item` itself, since `lapin-ux-ui` needs libcosmic. |
| Crash log | Leapy's `lapin-ux-core-shim`, or `lapin-ux-core` itself | `lapin-ux-core` has no UI, so it can stay a plain dependency. |
| Lapin look (title bar, tabs, menu) | Burrow's `lapin.rs`, which draws them with Lapin UX's colours | Burrow's own iced port is also only planned, so the colours are the part to share, not code. |
| File dialogs | `rfd` (as in Leapy), or `ashpd` on Linux | One choice for all systems is simpler. |
| File drop on Wayland | Burrow's planned `wl_data_device` module (its phase 6) | See "Risks". |

Burrow draws its own title bar on every desktop. Whisker does not: it draws one
only in a Lapin session.

## Phases

Each phase is one pull request, with `Refs #N` for the issues it touches.

### Phase 0: groundwork

- Decide the home of the shim crates (Leapy's repository, a new shared one, or a
  copy), and the shared Lapin colours.
- Lapin session check: Lapin UX's own mime list is read only when
  `XDG_CURRENT_DESKTOP` contains `LapinUX` (see "Default editor" in
  `docs/TECHNICAL.md`), so Whisker uses the same test. Burrow's
  `LAPIN_UX_TERMINAL=1` is a separate override; Whisker needs one too
  (name to be decided) so the Lapin look can be tried on other desktops.
- Add `TESTING.md` sections per system.

Done when: the remaining open questions below are answered and written down.

### Phase 1: build on the shim, beside libcosmic

- Whisker builds against either libcosmic or the shim from the same source,
  chosen by a Cargo feature. libcosmic stays the default.
- Port the `Application` trait, `Task`, `Action::App` wrapping (18 uses), dialogs,
  `text_input`, `scrollable`, `mouse_area`, icons and theme.

Done when: `cargo test --locked` passes on both, and the shim build starts and
edits a file.

### Phase 2: editor widget and menu bar

- `editor.rs` and `menu_bar.rs` use `iced::core` text and renderer types. Port
  them to upstream iced 0.14's API, which differs from COSMIC's fork.
- Menus draw inside the window on plain iced. Check the long, scrolling Encoding
  and Language menus near the window edge.

Done when: typing, selection, multi-caret, column selection, folding, minimap,
IME input and every menu behave as on the libcosmic build.

### Phase 3: window chrome and look

- In a Lapin session: no system frame; draw the title bar with the icon and
  window buttons, using window drag, resize edges, minimise and maximise.
- Elsewhere: the system's own frame, with the menu bar and tabs in the window.
- Tabs, menus, status bar and dialogs follow Leapy and Burrow's styles. Light and
  dark follow the system's setting while it runs.

Done when: a Lapin session shows the Lapin title bar and the other systems show
their own frame, with correct light and dark in both.

### Phase 4: platform gaps

| Area | Linux | Windows | macOS |
|---|---|---|---|
| Save as administrator | `pkexec` as now | Off | Off |
| Print | `lp` as now | Save as PDF only | `lp` |
| Dropping files from the file manager | Wayland module, X11 file drop | System file drop | System file drop |
| Single instance, launch files | as now | Replace | Replace |
| Several windows | iced `daemon` | same | same |
| Settings folder | as now | The system's per-user config folder | Same |
| Shortcuts | Ctrl | Ctrl | Cmd, and a decision on the global menu bar |
| Fonts | System monospace | System monospace | System monospace |

Done when: every row works on its system, or is documented as off.

### Phase 5: switch over

- Make the shim the only build. Delete the libcosmic feature, the PKGBUILD library
  patches, and the `lapin-ux-ui` dependency.
- Rewrite the `CLAUDE.md` rules for shared crates, patches and screen readers.
  Update `docs/TECHNICAL.md`, `README.md`, `CREDITS.md` and the packaging.
- Packaging for Windows and macOS, and the Arch package.

Done when: the Lapin UX retest list passes on real hardware, and the other
systems' lists have no open blockers.

## Testing

I can build and `cargo check --target` the Windows build from a Linux machine. I
cannot run Windows or macOS, so those lists are retested by hand.

- Lapin UX session (the main system, retested before phase 5).
- GNOME on Wayland, KDE Plasma on Wayland and X11, Sway.
- Windows, and macOS.
- One machine with no working graphics driver, for the software renderer.

Things a build cannot check, so they stay on the retest list every time:
printing, file dialogs, drag and drop, `pkexec`, window chrome, light and dark
switching while the editor runs, and IME input.

Each bug gets an issue with a system label. When a fix merges, comment what to
retest and add `fixed: needs retest`. Close only after a retest on real
hardware.

## What we give up

- **Screen readers.** iced 0.14 has none. Whisker would lose it on every
  system, Lapin UX included, which today has it through libcosmic's `a11y`
  feature. Adding it back would be its own project (Burrow plans `accesskit`).
- **The Lapin UX library patches** to libcosmic (text contrast, drag and drop).
  Their effect has to be rebuilt or dropped.
- **Menus that reach past the window.** Plain iced draws them inside the window.
- **The system frame on GNOME Wayland** is iced's basic fallback, not a full
  native one.

## Risks

- **File drop on Wayland.** winit has no file drop there. Without the module
  above, dropping files onto Whisker stops working on Lapin UX.
- **The editor widget.** Phase 2 is the largest and least predictable.
- **One binary means the main system carries every regression.** The feature
  switch in phase 1 keeps libcosmic as the default until phase 5.
- **Newer libcosmic-only widgets.** The editor's right-click menu uses
  libcosmic's `context_menu`, `menu::items` and `surface::Action`, which Leapy's
  shim does not cover. It needs an iced overlay of its own, in phase 2 or 3.
- **Icons from the desktop's icon theme.** The tab strip's "+" button uses
  `list-add-symbolic`, which another desktop or Windows may not have. Bundle the
  few icons Whisker needs, as Burrow plans to.
- **iced is pinned at 0.14.** Moving later means redoing phase 2's work.
- **Two ports of one design.** Burrow and Whisker both plan an iced port with
  Lapin colours. Without a shared crate, the looks can drift.

## Open questions

1. Where do the shared shim crates live?
2. What is the override variable for the Lapin look outside a Lapin session?
   (Detection itself is settled: `XDG_CURRENT_DESKTOP` contains `LapinUX`.)
3. Does macOS use the global menu bar or one in the window?
4. Does `lapin-ux-core` stay as a dependency, or is the crash log copied?
5. Is the file chooser `rfd` everywhere, or `ashpd` on Linux?
6. Are Flatpak and a Windows installer part of the first release?
