# Third-party notices

Leno contains or ships the work below. The rest of Leno is covered by [its own license](LICENSE.md).

## In the crates

### UI SDK core

Copyright 2026 Vercel, Inc. [Apache License 2.0](crates/leno/LICENSE-ui-sdk).

- **Source:** [revision 15e4f4b](https://github.com/vercel-labs/ui/tree/15e4f4b19f7c0f1efaa51ce092f0d967758267c9/packages/core). It has no `NOTICE` file.
- **Changes:** `leno` translates the interaction logic and test scenarios from TypeScript into Rust. Inputs and returned effects replace browser listeners, timers and DOM operations. Each adapted module says so in its first line. The [behavior index](crates/leno/behaviors.md) maps the two.
- **Bindings:** some of `leno-rune` and `leno-gpui` adapts interaction patterns from the UI SDK components.
- Each of the three crates carries the license as `LICENSE-ui-sdk`.

### Phosphor Icons

The shapes in both kits' `icons.rs`, and in the site's icons, come from [Phosphor Icons](https://github.com/phosphor-icons/core).

```text
MIT License

Copyright (c) 2023 Phosphor Icons

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## On the site

| Work | Copyright | License | License file on the site |
| --- | --- | --- | --- |
| [Arene](https://github.com/arc1hq/arene), the interface around the previews | 2026 arc1 | MIT | `arene-license.txt` |
| Phosphor Icons | 2023 Phosphor Icons | MIT | `core-license.txt` |
| Geist and Geist Mono fonts | 2024 The Geist Project Authors | SIL Open Font License 1.1 | `geist-license.txt`, `geist-mono-license.txt` |
| Inter font | 2016 The Inter Project Authors | SIL Open Font License 1.1 | `wasm/Inter-LICENSE.txt` |
| Pierre Highlights | See its notice | Apache-2.0 | `highlights-license.txt`, `highlights-notice.txt` |
| React, Base UI and the other scripts of the page menu and search | See the file | Mostly MIT | `page-actions-licenses.txt` |
| StyleX | Meta Platforms, Inc. and affiliates | MIT | `stylex-license.txt` |
| UI SDK core, inside the WebAssembly files | 2026 Vercel, Inc. | Apache-2.0 | `ui-sdk-license.txt` |
| Rune, inside `leno_bg.wasm` | 2026 Anomaly | MIT | `wasm/rune-license.txt` |
| GPUI and every other Rust crate inside the WebAssembly files | See the file | Various | `wasm/rust-licenses.txt` |

GPUI's shaders include work under the MIT license by Microsoft Corporation and by Eric Lengyel, copyright 2017 ([Slug](https://github.com/EricLengyel/Slug)).

The ChatGPT and Claude marks in the page menu are trademarks of OpenAI and Anthropic. They name the services that the links open.

[docs/rust-licenses.mjs](docs/rust-licenses.mjs) writes the list of Rust crates and their license texts. It works for any binary in the workspace, so use it for the `leno` command too.
