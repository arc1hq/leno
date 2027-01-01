# Changelog

## Unreleased

## 0.2.0 (2027-01-01)

### Changes that can break your code

- `leno-theme`: `Metrics` has the new fields `board`, `canvas`, `carousel`, `color_picker`, `composer`, `stepper`, `timeline` and `week`, and `Sizes` has `file_input` and `stars`. If you build one field by field, end it with `..METRICS`, `..METRICS.regular` or `..METRICS.compact`.
- `leno`: `behavior::spans::Options` has the new fields `fold`, `overhang` and `lanes`. End it with `..Options::default()`.
- `leno`: `behavior::transfer::Board` can no longer be built outside the crate. Call `Transfer::new` and change its `options`.
- `leno`: a `match` without a `_` arm needs the new variants of `viewport::Reason` (`PanKey`) and of the inputs of `area`, `async_options`, `spans` and `viewport`.
- `leno-rune`: `drawer::Drawer` is no longer `Send` or `Sync`.

### Updating an app

- `leno update` moves an app to the version of your `leno` and keeps your edits. Install the new `leno-cli`, then run it in your app.
- `leno add` and `leno diff` work in apps that use an earlier version, and `add` says when a newer one has the component.

### New components

All of them come for both GPUI and Rune.

- **Dates:** Calendar, Date Picker, Date Input and Time Input. In the date picker, people can also type the date or the range.
- **Forms:** Color Picker, Composer, Editable, File Input, Image Cropper, Rating, Token Input, Trigger Menu and Wheel Picker.
- **Navigation:** Pagination and Stepper.
- **Display:** Board, Sortable, Swipe Actions, Timeline and Week View.
- **Layout:** Canvas and Carousel. The view of a canvas moves along when something is held near its edge.

### New in existing components

- Drawers can rest at several sizes, with `snaps`. The page behind can stay usable at the small ones.
- Combobox, Autocomplete and Command load their options while people type, and the next page near the end of the list. They show and announce loading, failures and the number of results, and offer a retry.
- Tree rows can be moved by dragging or with the keyboard: `reorder` in GPUI, `build_reorder` in Rune.
- In Rune, `Textarea::return_submits` lets Return submit, and `bind` on Input and Textarea adds more to the editor, such as a trigger menu.

### New in the bindings

- `leno-gpui` and `leno-rune`: `area`, `async_options`, `calendar`, `canvas`, `carousel`, `composer`, `connect`, `date_field`, `file_input`, `image_cropper`, `inline_edit`, `lasso`, `movement`, `pagination`, `rating`, `reorder`, `resize`, `spans`, `stepper`, `swipe_actions`, `timeline`, `transfer`, `trigger_menu`, `viewport` and `wheel_picker`. `leno-rune` also has `token_input`. In GPUI, `input` holds tokens itself.
- Both export `color` and `week` from `leno`.
- A popup can hang from a larger element than its trigger, such as a field: `Popup::trigger` with `Popup::attach` in GPUI, `Popup::anchored_to` in Rune.
- GPUI text fields can grow with their text (`Input::grows`), submit with Enter (`Editor::set_return_submits`) and change a part of the text (`Editor::replace`).

### New in the core

- `behavior`: `snap_points`, `token_text`, `trigger`, `wheel_picker` and `spans::board`.
- `pattern`: `board`, `calendar`, `canvas`, `carousel`, `composer`, `date_field`, `files`, `image_cropper`, `pagination`, `rating`, `stepper`, `timeline`, `trigger_menu` and `week`.
- `util`: `color`, `date` and `undo`.
- `async_options` says what a list should show and announce, and loads the next page near its end.
- `spans` can fold a long track into columns, let a span hang over the range, and carry one from the keyboard.
- `movement` and `resize` have drafts for arrow keys. `movement` also lines items up with others and keeps a group rigid.
- `reorder` can keep a list laid out while an item moves, and `tree_reorder` can drop into branches.

### Fixes

- Rune: a tap on the trigger of an open popover closes it. It closed and opened again.
- Rune: a popover stays open when a slider inside it is pressed.
- Rune Resizable: the panes can be dragged after the app replaces their model.
- Rune: in a browser, the picked rows and cells of a table say that they are selected.
- GPUI: arrow keys pressed inside a control of a toolbar stay with that control.
- `swipe_actions`: a small drag no longer runs the action of a row with a wide tray.
- `spans`: the edge of a span no longer jumps to the pointer when a resize starts, and a move keeps the length of a span that is off the grid.
- `transfer`: an item can go back to the list it came from, even if that list is full.
- `reorder` and `transfer`: an item that gets disabled while its group moves stays behind.
- `movement` and `resize`: announcements round positions and sizes to one decimal.

These fixes are in files that `leno add` copies. An app that has such a file gets them with `leno update`.

- Rune Slider: the thumb stays under the pointer on right-to-left pages.
- GPUI Field: a press on the label keeps focus in the field, also inside an element that takes focus.
- GPUI fields: the focus ring and the shadow no longer tint a translucent or disabled field. The ring follows corners that you restyle.
- GPUI Scroll Area: content that scrolls sideways starts at its right end on right-to-left pages.

## 0.1.0 (2026-12-31)

The first release.

- `leno`: interaction logic for any renderer.
- `leno-gpui` and `leno-rune`: input, focus and accessibility for GPUI and Rune.
- `leno-theme`: colors, type, sizes and motion.
- The `leno` command, which copies styled components into your app.
