# Contributing to Whisker

Thank you for your help. Whisker is the text and code editor of [Lapin UX](https://github.com/znraznra/lapin-ux). Lapin UX is a desktop for people who want things to work. You do not need to write code to help. Testing Whisker and telling us what is wrong is also a big help.

## Ways to help

- **Test Whisker on your own computer.** Report what does not work. Only a real desktop can check printing, file dialogs and drag and drop.
- **Pick a bug or a feature** from the [issue list](https://github.com/znraznra/whisker/issues).

## Report a bug

1. Read the [open issues](https://github.com/znraznra/whisker/issues). If the bug is there, add what you know to it.
2. If the bug is not there, open a new issue with the **Bug report** template.
3. Say what you did, what you expected and what happened.
4. Start `whisker` from a terminal. Attach the text that it shows. This saves much time.

## Send a change

You need Arch Linux (or an Arch-based system) and Rust. The first build takes a long time.

1. Fork the repository and make a branch.
2. Build with `cargo build` and try your change.
3. Run `cargo test`. All tests must pass.
4. Open a pull request and fill in the template.

### Rules that protect the computers of other people

Read [CLAUDE.md](CLAUDE.md) fully before you change anything. It is for people and for AI assistants.

- **The editor writes only the files that you save and its own folder** (`~/.config/dev.lapinux.Whisker`). It must not change shared COSMIC or GTK settings. It must not change `mimeapps.list`.
- **No network access.** Everything stays on the computer.
- **Never lose text.** Saving writes a temporary file, then renames it. If a file, an encoding, printing or `pkexec` causes an error, show the error to the user. Do not panic.

### Words are important

Lapin UX is a desktop that you already know how to use. It has a zero learning curve. In the README, the docs, the package descriptions, the text on the screen and the commit messages, say what the thing does. Do not compare it to another operating system or use its version names. Call the key the **Super** key.

### Write in Simplified Technical English

The README and the docs use [ASD-STE100](https://www.asd-ste100.org/) Simplified Technical English. Use these rules when you change them:

- Write short sentences. Use 20 words or fewer in a procedure. Use 25 words or fewer in other text.
- Write one instruction in each sentence. Use the imperative form.
- Use the active voice and the simple present tense.
- Use the same word for the same thing every time.
- Do not use contractions, idioms or "etc.".

### Commits and issues

- Write the commit message in plain words. Say what changed and why.
- Refer to the issue with `Refs #123`. Do not use `Fixes #123`. Someone must check the fix on real hardware before the issue is closed.
- Make one change in each pull request when you can.

## Licence

Whisker is released under GPL-3.0-only. See [LICENSE](LICENSE). When you send a change, you agree that it is released under GPL-3.0-only. Third-party parts keep their own licences. [CREDITS.md](CREDITS.md) lists them.
