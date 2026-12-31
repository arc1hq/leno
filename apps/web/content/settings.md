# Rune settings form

Edit a project name and an Auto-save switch. Save commits both values in memory. Discard asks for confirmation.

## Set up

[Set up your app](#installation/set-up-your-app), then copy the controls this form uses.

```sh
leno add button switch input alert-dialog
```

Leno’s repository holds the whole app. From its root, run the headless tests.

```sh
cargo test --locked --manifest-path examples/settings/Cargo.toml
```

## Draft state

Start `src/main.rs` with the draft and saved values. Keep the [editor](./api/leno_rune_ui/input/struct.Input.html#method.build) and [alert](./api/leno_rune_ui/alert_dialog/fn.alert_dialog.html) in `Settings`. Save and Enter both trim the name and reject empty input.

```rust
{{model}}
```

## View and focus

Wrap the form in [`overlay::root`](./api/leno_rune/overlay/fn.root.html). Confirming Discard restores the snapshot and disables the trigger. `focus_when_shown` moves focus to the name field after rendering.

```rust
{{view}}
```

## Window

Finish `src/main.rs` by passing the state constructor and view to Rune.

```rust
{{main}}
```

## Headless test

Save this test as `src/tests.rs`. It checks validation, Enter submission, cancellation and focus restoration.

```rust
{{test}}
```
