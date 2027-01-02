# Installation

The `leno` command copies components into your app. The logic below them comes as crates.

The components need edition 2024. Rune apps need Rust {{rust}} or newer, and GPUI apps need Rust {{gpuiRust}} or newer.

## Install the command

```sh
cargo install leno-cli
```

This gives you a program called `leno`.

## Set up your app

Run `init` in the folder that holds your `Cargo.toml`. In a new app, say what draws it.

```sh
leno init --renderer gpui
```

```text
  create  src/ui/style.rs
  create  src/ui/theme.rs   your colors and sizes
  create  src/ui/mod.rs
  edit    src/main.rs       mod ui;
  edit    Cargo.toml        + gpui 0.3.0, gpui_platform 0.3.0, leno-theme 0.1.0
  create  leno.lock
```

An app that uses Rune or GPUI already needs only `leno init`. Commit `leno.lock`. It records the Leno version and the original of each file.

If `src/ui` exists already, `leno` proposes `--path src/leno_ui`. In a workspace, choose the package with `--package`.

## Add components

```sh
leno add button
```

```text
  create  src/ui/button.rs
  create  src/ui/controls.rs   needed by button
  create  src/ui/spinner.rs    needed by button
  edit    src/ui/mod.rs        3 modules
  edit    Cargo.toml           + leno-gpui 0.1.0
  edit    leno.lock
```

The files are yours to edit. Every [Rune](./components/rune) and [GPUI](./components/gpui) component page shows its own command. If the app is not set up yet, `add` does that in the same step.

| Command | What it does |
| --- | --- |
| `leno add select dialog` | Copies several components at once |
| `leno list` | Shows what you have, what you edited and what else there is |
| `leno diff` | Shows your edits against the originals |
| `leno update` | Moves the app to the version of your `leno` |

`add` never replaces a file you edited. `--overwrite` does, for the components you name. Use `--dry-run` to see the changes of `init` or `add` without making them.

## Update

Get the new command, then run `update` in your app. It replaces the files you did not edit and merges what is new into the others.

```sh
cargo install leno-cli
leno update
cargo check
```

If you and Leno changed the same lines, the file gets `<<<<<<<` marks as in Git. Choose at each of them. Use `--dry-run` to see the changes first.

## Scripts and agents

`leno` asks a question only in a terminal, and only if it cannot know the answer. Elsewhere it stops with code 4, changes nothing and names the flag to use. Add `--no-input` to never be asked, or `--json` for output that a program can read.

| Exit code | Meaning |
| --- | --- |
| 0 | Done, or nothing to do |
| 1 | Failed or refused. Nothing changed |
| 2 | Wrong command line |
| 3 | Updated, but merge conflicts are left for you |
| 4 | An answer is needed. Nothing changed |

Coding agents can learn Leno from its [skill](https://leno.rs/.well-known/agent-skills/leno/SKILL.md). It tells them where to start, how to customize components and how to build larger interfaces. This adds it to your project:

```sh
npx skills add arc1hq/leno
```

Every page of this site is also Markdown at its address with `.md` at the end, and [llms.txt](https://leno.rs/llms.txt) is the index.

## Rune apps

`init` adds `leno-rune` and `leno-theme`. Rune is not on crates.io, so `leno-rune` comes from its Git repository by release tag. Your app must use the same Rune revision.

```toml
{{dependencies}}
```

The features cover embedded fonts, Metal on macOS and X11 on Linux. A new app gets all of them. In an app that already uses Rune, `init` leaves yours alone.

Next, [build a view](#rune-ui/build-a-view), or read the [settings example](#settings), a complete app.

## GPUI apps

`init` adds `leno-theme` from crates.io. `add` brings `leno-gpui` with the first component that needs it.

```toml
{{gpuiDependencies}}
```

A new app also gets `gpui_platform`, which opens the window. Its features cover runtime shaders on macOS, and Wayland and X11 on Linux. GPUI must come from crates.io, version 0.3. Its Git version has types that do not fit `leno-gpui`.

Next, [build a view](#gpui-ui/build-a-view), or read the [settings example](#gpui-settings), a complete app.

## Only the crates

You can skip the components and draw everything yourself. `leno` holds the behaviors and `leno-theme` the design tokens. Neither needs a renderer.

```sh
cargo add leno leno-theme
```

Start with a [first behavior](#first-behavior).
