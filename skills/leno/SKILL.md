---
name: leno
description: Builds UI in Rust apps with Leno, for GPUI or Rune. Use in a project with a leno.lock file or a leno crate, when adding, theming or updating its components, or when a GPUI or Rune app needs a new control, screen, or interaction such as drag and drop, a canvas, a tree or a command palette.
---

# Leno

The `leno` command copies styled components into the app, as files the app owns. Their behavior (keys, focus, dismissal, dragging) comes from crates. Work from the top layer down, and stop at the first one that does the job:

1. A finished component, from `leno add`
2. The bindings `leno-gpui` or `leno-rune`: events, focus and accessibility for elements you draw
3. The behaviors in `leno`: state machines without a renderer

## Start

```sh
cargo install leno-cli
leno init --renderer gpui    # or rune. Only in an app without Leno
leno list                    # every component, and which ones the app has
leno add select dialog       # copies them into src/ui
```

`leno` never waits for input here. Exit code 4 means that it needs an answer, and the error names the flag. In a workspace, add `-p <package>`. Commit `leno.lock`.

Before you use a component, read its page: `https://leno.rs/components/<gpui|rune>/<name>.md` has tested examples, the API, styling and keys. Then read the guide of the renderer once, for the state each control needs: [GPUI](https://leno.rs/docs/gpui-ui.md) or [Rune](https://leno.rs/docs/rune-ui.md). The site describes the newest release, so where it differs from `src/ui`, the files are right.

## Components

- **Actions:** `button`, `button-group`, `toolbar`, `toggle`
- **Text:** `input`, `textarea`, `password-input`, `number-input`, `otp-input`, `editable`, `token-input`, `trigger-menu`, `composer`, `field`
- **Choices:** `checkbox`, `radio`, `switch`, `segmented-control`, `select`, `combobox`, `autocomplete`, `listbox`
- **Dates:** `calendar`, `date-picker`, `date-input`, `time-input`, `wheel-picker`
- **Values and media:** `slider`, `rating`, `color-picker`, `file-input`, `image-cropper`
- **Navigation:** `tabs`, `menubar`, `pagination`, `stepper`, `tree`, `command`
- **Overlays:** `dialog`, `alert-dialog`, `drawer`, `popover`, `dropdown`, `context-menu`, `tooltip`, `hover-card`
- **Feedback:** `toast`, `progress`, `meter`, `spinner`, `skeleton`
- **Data:** `table`, `board`, `sortable`, `swipe-actions`, `week-view`, `timeline`, `badge`, `avatar`, `kbd`
- **Layout:** `resizable`, `scroll-area`, `accordion`, `collapsible`, `carousel`, `canvas`, `separator`

## Rules for every view

- **The app owns the value.** A control proposes a change. Store it, or the control shows the old value again.
- **Models live in the view or app state.** Create each `Model`, `Entity` or `Popup` once. One made during render loses its focus, selection and open state.
- **Keys are stable and unique.** Turn an index into your own key before you reorder rows or start async work.
- **GPUI:** call `cx.notify()` after a change. Send unhandled Tab and Shift+Tab to `Window::focus_next` and `focus_prev` at the root. Mount one `Toaster` per window.
- **Rune:** wrap the window in one `leno_rune::overlay::root`. Call `poll` from the poll hook for the models that need it, such as toasts, tooltips and boards.

## Customize

Take the first of these that is enough:

1. **Everything:** colors, spacing and density in `src/ui/theme.rs`
2. **One kind of component:** its size in `theme.metrics`
3. **One part of one control:** its `style_…` methods, such as `style_thumb`
4. **Anything else:** edit `src/ui/<name>.rs`

Draw your own elements with the colors and sizes of the theme too, so that dark mode and density keep working. See [theming](https://leno.rs/docs/styling.md). `leno diff` shows the edits, and `leno update` merges new releases into them. After exit code 3, resolve the `<<<<<<<` marks.

## Complex UI

Begin with the component closest to the hardest interaction, and put the rest around it:

| To build | Begin with | Logic to extend it |
| --- | --- | --- |
| Design tool, node editor, whiteboard | `canvas` | `viewport`, `connect`, `lasso`, `movement`, `resize` |
| Kanban, planner | `board`, `sortable` | `transfer`, `reorder`, `auto_scroll` |
| Scheduler, video or audio tracks | `week-view` | `spans`, `spans::board` |
| Editor or file manager window | `resizable`, `tree`, `tabs`, `menubar`, `command` | `tree_collection`, `tree_reorder` |
| Data grid | `table` | `cell_range`, `selection`, `inline_edit` |
| Chat with mentions and files | `composer`, `token-input`, `trigger-menu` | `trigger`, `token_text` |
| Search over a server | `combobox`, `command` | `async_options`, `filter` |

When no component fits:

1. Find the logic in the [list of behaviors](https://leno.rs/docs/all-behaviors.md). Undo, dates, colors and gesture math are there too.
2. Use its binding in `leno_gpui` or `leno_rune` if there is one. The copied components are examples of that.
3. Otherwise you are the host: turn events into inputs, apply every effect, and supply the time. Read the [host contract](https://leno.rs/docs/host.md).
4. Give each value one owner, as in [compose behaviors](https://leno.rs/docs/compose.md).

Keep what is dragged as a draft, and save on release. Every drag also needs a way to do it with the keyboard.

## Done

- `cargo check` and `cargo clippy` pass.
- A headless test presses the keys and moves the pointer. Copy the setup from the settings example for [GPUI](https://leno.rs/docs/gpui-settings.md) or [Rune](https://leno.rs/docs/settings.md).
- Every control has an accessible name and works from the keyboard. Escape closes the top layer, and focus goes back to what opened it.

Index of the docs: https://leno.rs/llms.txt
