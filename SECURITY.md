# Security Policy

Whisker opens and saves the files that you choose. It can save a file as administrator through `pkexec`. It prints through CUPS. For this reason, security problems are important. Thank you for helping to keep Whisker safe.

## Supported versions

Whisker is a preview. Only the latest code on `main` is supported.

## Report a problem

Do not open a public issue. Use the **Security** tab of the repository and choose **Report a vulnerability** ([direct link](https://github.com/znraznra/whisker/security/advisories/new)). Tell us what is affected, how to cause the problem and what you think the impact is.

Volunteers maintain Whisker. We try to reply in one week, but we cannot promise it.

## In scope

- **Save as administrator.** Anything that writes a file other than the file that the user chose. Anything that lets other people read the temporary copy.
- **Files that make the editor run a program.** Also files that make the editor read or write other files than the ones that the user opened or saved.
- **The session and settings files** in `~/.config/dev.lapinux.Whisker`. They hold unsaved text. Report them if other people can read them.
- **Printing.** A file name or a printer name that becomes an option to `lp`.

## Not in scope

Problems in libcosmic, syntect, CUPS, polkit or the crates of Lapin UX belong to those projects. Send normal bugs to the [issue tracker](https://github.com/znraznra/whisker/issues).
