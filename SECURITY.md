# Security Policy

Whisker opens and saves the files you choose, can save a file as administrator through `pkexec`, and prints through CUPS. Security problems matter here too. Thank you for helping keep it safe.

## Supported versions

Whisker is still a preview, and only the latest code on `main` is supported.

## Reporting a problem

Please don't open a public issue. Use the repository's **Security** tab and choose **Report a vulnerability** ([direct link](https://github.com/znraznra/whisker/security/advisories/new)). Say what is affected, how to reproduce it, and what you think the impact is.

Whisker is maintained by volunteers, so we aim to reply within a week, but can't promise it.

## What is in scope

- **Save as administrator**: anything that writes a file other than the one the user chose, or keeps the temporary copy readable by others.
- **Files that make the editor run something**, or read or write outside what the user opened or saved.
- The **session and settings files** in `~/.config/dev.lapinux.Whisker`, which hold unsaved text: written where other people can read them.
- **Printing**: a file name or printer name that ends up as an option to `lp`.

## Not in scope

Problems in libcosmic, syntect, CUPS, polkit or Lapin UX's own crates belong to those projects. Everyday bugs go to the normal [issue tracker](https://github.com/znraznra/whisker/issues).
