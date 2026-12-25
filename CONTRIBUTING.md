# Contributing to Whisker

Thanks for wanting to help. Whisker is the text and code editor for [Lapin UX](https://github.com/znraznra/lapin-ux), a desktop for people who just want things to work. You don't have to write code to make it better. Testing it and telling us what broke is just as valuable.

## Ways to help

- **Test it on your own computer** and report what doesn't work. Printing, file dialogs and drag and drop can only be checked on a real desktop.
- **Pick up a bug or a feature** from the [issue list](https://github.com/znraznra/whisker/issues).

## Reporting a bug

1. Check the [open issues](https://github.com/znraznra/whisker/issues) first. If it's there, add what you know to it.
2. Otherwise open a new one with the **Bug report** template.
3. Say what you did, what you expected and what happened instead.
4. Attach the terminal output from starting `whisker` from a terminal. It saves a lot of guessing.

## Sending a change

You'll need Arch Linux (or an Arch-based system), Rust, and a little patience: the first build takes a while.

1. Fork the repository and make a branch.
2. Build with `cargo build` and try your change.
3. Run `cargo test`. All tests must pass.
4. Open a pull request and fill in the template.

### Rules that protect other people's computers

Please read [CLAUDE.md](CLAUDE.md) in full before changing anything. It is written for both people and AI assistants.

- **The editor writes only what you save, plus its own folder** (`~/.config/dev.lapinux.Whisker`). It must not change shared COSMIC or GTK settings or `mimeapps.list`.
- **No network access.** Everything stays on the computer.
- **Never lose text.** Saving writes a temporary file and renames it. Errors from files, encodings, printing and `pkexec` are shown to the user, not turned into a panic.

### Words matter

Lapin UX is described as a desktop you already know how to use, with a zero learning curve. In the README, docs, package descriptions, on-screen text and commit messages, describe what the thing does and don't compare it to another operating system or its version names. Call the key the **Super** key.

### Commits and issues

- Write the commit message in plain words: what changed and why.
- Refer to the issue with `Refs #123`, not `Fixes #123`. Bugs here are closed only after someone confirms the fix on real hardware.
- Keep one change per pull request where you can.

## Licence

Whisker is released under GPL-3.0-only, see [LICENSE](LICENSE). By sending a change you agree that it is released under GPL-3.0-only. Third-party parts keep their own licences, listed in [CREDITS.md](CREDITS.md).
