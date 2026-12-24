# Credits

Whisker is released under GPL-3.0-only (see [LICENSE](LICENSE)). It builds on
these projects, each under its own licence.

| Part | Used for | Licence | Source |
|---|---|---|---|
| libcosmic and iced (System76 and the iced authors) | Windows, widgets, text rendering | MPL-2.0 | [pop-os/libcosmic](https://github.com/pop-os/libcosmic) |
| `encoding_rs` | Reading and converting encodings | (MIT / Apache-2.0) and BSD-3-Clause for its WHATWG data, see below | [hsivonen/encoding_rs](https://github.com/hsivonen/encoding_rs) |
| `chardetng` | Detecting encodings | MIT / Apache-2.0 | [hsivonen/chardetng](https://github.com/hsivonen/chardetng) |
| `regex` | Find and Replace with regular expressions | MIT / Apache-2.0 | [crates.io](https://crates.io/crates/regex) |
| `syntect` | Syntax colours | MIT | [trishume/syntect](https://github.com/trishume/syntect) |
| `unicode-width` | Column positions for wide characters | MIT / Apache-2.0 | [crates.io](https://crates.io/crates/unicode-width) |
| `lapin-ux-core`, `lapin-ux-ui` | Title bar, list styles, screen reader helpers, crash log | GPL-3.0-only | [znraznra/lapin-ux](https://github.com/znraznra/lapin-ux) |

**Inspiration.** The feature set (tabs, session restore, encodings, find and
replace, folding, line operations) takes its inspiration from Notepad++, a
separate project. No Notepad++ code or artwork is used.

## Trademarks

Whisker is an independent project, not affiliated with or endorsed by
Microsoft. It ships no Microsoft logos, artwork or proprietary fonts.
Microsoft, Windows, Fluent and Selawik are trademarks of the Microsoft group of
companies. Other names belong to their owners.

## WHATWG Encoding Standard data (in `encoding_rs`)

`encoding_rs` includes data derived from the WHATWG Encoding Standard, under this licence:

```text
Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
