# Leno

A UI SDK for Rust: interaction logic for any renderer, bindings for [GPUI](https://crates.io/crates/gpui) and [Rune](https://github.com/anomalyco/rune), and styled components that are copied into your project.

[Documentation](https://leno.rs/docs) · [Components](https://leno.rs/components/rune) · [Changelog](CHANGELOG.md)

## Install

```sh
cargo install leno-cli
```

In an app that uses GPUI or Rune:

```sh
leno init          # adds the crates and a theme
leno add button    # copies the component into src/ui
```

Commit `leno.lock`. It records the original of each copied file, so `leno diff` can show your changes and `leno update` can keep them.

For coding agents, `npx skills add arc1hq/leno` adds a [skill](skills/leno/SKILL.md) that explains how to use and extend Leno.

## Crates

| Crate | Purpose |
| --- | --- |
| [`leno`](crates/leno) | Interaction logic as state machines. No dependencies, no renderer |
| [`leno-gpui`](crates/leno-gpui) | Input, focus and accessibility for GPUI |
| [`leno-rune`](crates/leno-rune) | Input, focus and accessibility for Rune |
| [`leno-theme`](crates/leno-theme) | Colors, type, sizes and motion |
| [`leno-cli`](crates/leno-cli) | The `leno` command, with the [component sources](crates/leno-cli/kits) |

The crates work without the components. `leno-rune` is used from this repository by release tag, because Rune is not on crates.io.

## Compatibility

| | Rust | Renderer |
| --- | --- | --- |
| `leno`, `leno-theme`, `leno-cli` | 1.89 | |
| `leno-gpui` | 1.100 | GPUI 0.3 |
| `leno-rune` | 1.99 | Rune at the revision in [`Cargo.toml`](Cargo.toml) |

Before 1.0, a minor version can contain breaking changes.

## Examples

```sh
cargo run --manifest-path examples/gpui-settings/Cargo.toml    # styled components, GPUI
cargo run --manifest-path examples/settings/Cargo.toml         # styled components, Rune
cargo run -p leno-rune --example dropdown                      # bindings only
cargo run -p leno --example menu                               # logic only, in the terminal
```

## Development

[AGENTS.md](AGENTS.md) describes the layout of the repository and the checks. Report vulnerabilities as described in [SECURITY.md](SECURITY.md).

## License

The crates are licensed under [Apache-2.0](LICENSE-APACHE), and the copied components under [MIT-0](LICENSE-MIT-0). `icons.rs` keeps the MIT notice of its icons. See [LICENSE.md](LICENSE.md) and [THIRD-PARTY.md](THIRD-PARTY.md).
