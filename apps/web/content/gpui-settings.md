# GPUI settings form

Edit a project name and an Auto-save switch. Save commits both values in memory. Closing the window with unsaved edits opens a confirmation dialog.

## Set up

[Set up your app](#installation/set-up-your-app), then copy the controls this form uses.

```sh
leno add button switch input alert-dialog
```

Enable the headless test platform in your app’s `Cargo.toml`.

```toml
{{devDependencies}}
```

Leno’s repository holds the whole app. From its root, run the headless tests.

```sh
cargo test --locked --manifest-path examples/gpui-settings/Cargo.toml
```

## Draft state

Start `src/main.rs` with the draft and saved values. Create the [editor](./api/leno_gpui_ui/input/struct.Editor.html) once so selection and undo history survive renders. Subscribe to `InputEvent::Submit` to save on Enter.

`request_close` returns `false` while the [alert](./api/leno_gpui_ui/panel/struct.Popup.html#method.alert_dialog) is open. Confirming a close removes the window. Confirming Discard inside the form restores both fields and focuses the editor.

```rust
{{model}}
```

## View and focus

Pass the editor to [`Input::build`](./api/leno_gpui_ui/input/struct.Input.html#method.build). Call `cx.notify()` after changing a value. Route unhandled Tab and Shift+Tab events at the root so controls can handle them first.

```rust
{{view}}
```

## Window

Finish `src/main.rs` by constructing the view inside `open_window`. The app exits when the last window closes.

```rust
{{main}}
```

## Headless test

Save this test as `src/tests.rs`. It checks validation, Enter submission, initial focus on Cancel and focus restoration after Discard.

```rust
{{test}}
```
