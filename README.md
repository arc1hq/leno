# Leno

UI components and behaviors for Rust apps built with Rune or GPUI. The logic comes as crates. The components are copied into your project, so you can change them.

## Start

You need a Rust toolchain with edition 2024 and an app that uses Rune or GPUI.

```sh
cargo install leno-cli
```

Then, in your app:

```sh
leno init
leno add button
```

`init` sets up the crates and a theme. `add` copies a component into `src/ui/`, with the helper files it needs. `leno list` shows all 45, and `leno diff` shows what you changed. Commit `leno.lock` with your code.

Guides, API pages and live previews are at [leno.rs](https://leno.rs).

## What you get

| Part | How it reaches you |
| --- | --- |
| 45 styled [components](crates/leno-cli/kits) for each framework, and a small theme file | Copied into your app. The files are yours |
| [`leno-rune`](crates/leno-rune/README.md), [`leno-gpui`](crates/leno-gpui/README.md) | Crates. Input, focus and accessibility for one framework, without styles |
| [`leno`](crates/leno/README.md) | Crate. The interaction logic, with no dependencies |
| [`leno-theme`](crates/leno-theme/README.md) | Crate. Colors, type, sizes and motion |

Fixes to input, focus and accessibility arrive with a new crate version. A copied component changes only when you change it.

You can also use the crates alone and draw everything yourself.

`leno-rune` is used from this repository by release tag, because Rune is not on crates.io. The other crates come from crates.io.

## Status

- Leno is young. Until 1.0, a new minor version such as 0.2 can break your code.
- It is developed and tested on macOS and in browsers. Linux and Windows have had little testing.
- Rune and GPUI are young too. Each Leno release works with one version of each.

## Work on Leno

```sh
cargo run -p leno --example menu
cargo run -p leno-rune --example dropdown
cargo run -p leno-rune --example studio
```

The first is a [menu in the terminal](crates/leno/examples/menu.rs), driven by the core alone. The [dropdown](crates/leno-rune/examples/dropdown.rs) and the [background editor](crates/leno-rune/examples/studio/main.rs) use unstyled Rune bindings.

Two complete apps show the styled components, for [Rune](examples/settings/src/main.rs) and [GPUI](examples/gpui-settings/src/main.rs). Their tests open no window.

```sh
cargo test --locked --manifest-path examples/settings/Cargo.toml
cargo test --locked --manifest-path examples/gpui-settings/Cargo.toml
```

- [How the repo works](AGENTS.md), with all checks
- Kit guides: [Rune](crates/leno-rune-ui/docs/architecture.md), [Rune styling](crates/leno-rune-ui/docs/styling.md), [GPUI](crates/leno-gpui-ui/README.md)
- [Security](SECURITY.md)

## License

The crates are under [Apache-2.0](LICENSE-APACHE). Copied components are under [MIT-0](LICENSE-MIT-0), so your app needs no notice for them. The icon file is the exception and keeps a short notice. See [LICENSE.md](LICENSE.md) and [third-party notices](THIRD-PARTY.md).
