# leno

The command `leno` copies styled components into your Rust app, for GPUI or Rune. The files are yours to edit. Behavior such as focus, keys and dismissal stays in the crates `leno-gpui` and `leno-rune`, so `cargo update` still brings fixes.

```sh
cargo install leno-cli
```

## Start

In a new app, say what draws it:

```
$ leno init --renderer gpui
  create  src/ui/style.rs
  create  src/ui/theme.rs   your colors and sizes
  create  src/ui/mod.rs
  edit    src/main.rs       mod ui;
  edit    Cargo.toml        + gpui 0.3.0, gpui_platform 0.3.0, leno-theme 0.1.0
  create  leno.lock

Leno 0.1.0 is set up for GPUI.

Next: leno add button
```

In an app that uses GPUI or Rune already, `leno init` finds the renderer in `Cargo.toml`. Commit `leno.lock`: it records the Leno version and the original of each file.

## `leno add <component>..`

```
$ leno add button
  create  src/ui/button.rs
  create  src/ui/controls.rs   needed by button
  create  src/ui/spinner.rs    needed by button
  edit    src/ui/mod.rs        3 modules
  edit    Cargo.toml           + leno-gpui 0.1.0
  edit    leno.lock

Added button 0.1.0. Docs: https://leno.rs/components/gpui/button
```

- If the app is not set up yet, `add` does that in the same step.
- It never replaces a file you edited, or one that is not from Leno. `--overwrite` does, for the components you name and not for their helpers.
- An app has one Leno version. `add` always uses that one, even if this `leno` is newer. `leno update` moves the app.
- In a workspace, a new package starts at the version that the other packages use, if this `leno` has it. If it does not, and the packages share their versions through `workspace = true`, `leno` stops and changes nothing.

```
$ leno add buton
error: no item called "buton" in Leno 0.1.0 for GPUI
  Did you mean button?
```

## `leno list`

Shows what you have, what you edited, and the other components by category. It also works before `init`.

```
$ leno list
Leno 0.1.0, GPUI, src/ui

Installed
  button
  with them: controls, spinner, style, theme

Actions
  button-group       Join independently enabled buttons in a single row.
  toggle             Turn a button on or off, alone or in a group.
  ...
```

## `leno diff [component]..`

Shows your edits against the originals.

```
$ leno diff
  src/ui/theme.rs   +2 -2

See one:  leno diff theme
```

## `leno update`

Moves the app to the version of this `leno`, and keeps your edits. Get the new version first, with `cargo install leno-cli`.

```
$ leno update
Leno 0.1.0 -> 0.2.0, GPUI

  merge    src/ui/button.rs   your edits kept
  replace  src/ui/input.rs
  keep     src/ui/theme.rs    yours, and nothing new
  edit     Cargo.toml         leno-gpui 0.1.0 -> 0.2.0, leno-theme 0.1.0 -> 0.2.0
  edit     leno.lock

Updated. Next: cargo check
```

- Files you did not edit are replaced. Into the others, `leno` merges what is new.
- If both changed the same lines, the file gets `<<<<<<<` marks as in Git, and `leno` ends with code 3. Choose at each mark, then run `cargo check`.
- It stops before it merges into a file with changes that Git has no copy of. `--allow-dirty` goes on anyway.
- It prints a note for each component whose use changed.

## Options

| Option | For | Meaning |
| --- | --- | --- |
| `--dry-run` | `init`, `add`, `update` | Print the changes and write nothing |
| `--renderer gpui\|rune` | `init`, `add` | What draws the app. Needed once, if the dependencies do not tell |
| `--path <folder>` | `init`, `add` | The folder of the components. `src/ui` by default |
| `--overwrite` | `add` | Replace the files of the named components |
| `--allow-dirty` | `update` | Merge into files that Git has no copy of |
| `-p`, `--package <name>` | all | The package of a workspace |
| `--json` | all | Print one JSON document and ask nothing |
| `--no-input` | all | Ask nothing |

## In scripts, CI and agents

`leno` asks a question only in a terminal, and only if it cannot know the answer. Otherwise it stops with code 4, changes nothing, and names the flag:

```
$ leno init
error: my-app uses neither GPUI nor Rune yet. Choose what draws the components
  Use GPUI:  leno init --renderer gpui
  Use Rune:  leno init --renderer rune
```

| Exit code | Meaning |
| --- | --- |
| 0 | Done, or nothing to do |
| 1 | Failed or refused. Nothing changed |
| 2 | Wrong command line |
| 3 | Updated, but merge conflicts are left for you |
| 4 | An answer is needed. Nothing changed |

`--json` prints the same facts for programs. Codes such as `file_not_from_leno` and `which_renderer` are stable, sentences are not. For code 4, `questions[].answers[].run` holds the whole command to run next, with every flag you gave. Paths are as you would type them in the current folder. A wrong command line (code 2) prints its error as text on stderr, and no JSON. A dry run lists exactly what the real run then writes.

```
$ leno add button --json
{
  "schema": 1,
  "command": "add",
  "status": "nothing",
  "exit_code": 0,
  "package": "my-app",
  "renderer": "gpui",
  "to": "0.1.0",
  "actions": [],
  "items": [
    {
      "added": false,
      "docs": "https://leno.rs/components/gpui/button",
      "name": "button"
    }
  ]
}
```

## What it writes

Files in the component folder, `mod.rs` there, one `mod` line in `lib.rs` or `main.rs`, crates and settings in `Cargo.toml`, and `leno.lock`. Comments and layout stay. Everything is written together: if one file cannot be written, all are put back. If the process is killed, the next run names the files it had begun to change, if any, and stops until you have looked at them.

The settings are in `Cargo.toml`:

```toml
[package.metadata.leno]
renderer = "gpui"
path = "src/ui"
```

## Good to know

- Copied files need edition 2024. GPUI 0.3 needs Rust 1.100, and Rune needs Rust 1.99. The CLI itself builds with Rust 1.89.
- If `src/ui` or `src/ui.rs` exists already, or `main.rs` has a `ui` of its own, `leno` proposes `--path src/leno_ui`. The folders that Cargo builds programs from (`src/bin`, `examples`, `tests`, `benches`) cannot hold components.
- If `leno` finds no safe place for the `mod` line in `lib.rs` or `main.rs`, it leaves the file alone and prints the line.
- If you delete `mod.rs`, `leno init` writes it again with the components you have.
- `leno` does not touch `Cargo.lock`. If your CI uses `--locked`, run `cargo check` once and commit it.
- `leno-theme` is pinned with `=`, because it holds default colors and sizes.
- GPUI must come from crates.io, version 0.3. Its Git version has types that do not fit `leno-gpui`.
- The top of `mod.rs` allows lints such as `dead_code`, since an app uses only a part of each file. If your crate says `forbid` for one of them, Rust refuses that line. Use `deny` instead.

## License

The tool is Apache-2.0. The components it copies are MIT-0, so you need no notice for them. Their icons are from Phosphor, under MIT, and `icons.rs` carries that notice.
