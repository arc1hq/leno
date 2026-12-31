# GPUI bindings

`leno-gpui` connects Leno behaviors to GPUI events, focus and accessibility. The application owns the values and draws each control.

```sh
cargo add leno-gpui
```

For styled components, run `cargo install leno-cli`, then `leno init` and `leno add button` in your app. They are copied into `src/ui/` and use this crate. See [leno.rs](https://leno.rs).

## Bind a switch

Give the element a stable ID and an accessible name. The binding sets its switch role and checked state. Pointer and keyboard activation propose the next value through the same listener.

```rust
use gpui::{Context, Window, div, prelude::*};
use leno_gpui::choices::{Status, switch};

#[derive(Default)]
struct Audio {
    muted: bool,
}

impl Render for Audio {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let face = div()
            .id("mute")
            .aria_label("Mute audio")
            .child(if self.muted { "Muted" } else { "Sound on" });

        switch(face, self.muted, Status::Enabled, cx.listener(|view, next: &bool, _, cx| {
            view.muted = *next;
            cx.notify();
        }))
    }
}
```

To reject a change, return before assigning the value. `Status::Disabled` removes the control from keyboard traversal. `ReadOnly`, `Busy` and `Unavailable` keep it focusable and suppress activation.

## Focus and state

- Route unhandled Tab and Shift+Tab to `Window::focus_next` and `Window::focus_prev` in the host.
- Use `tabs::Group` for a set of items with one tab stop and arrow-key navigation. In `Group::toggles`, any number can be pressed and arrow keys only move focus.
- Use `disclosure::Disclosure` for a button that shows a panel. It returns the trigger and, while the panel is open or sliding, the panel. Keep padding inside the content so that it slides too.
- Keep one `scroll_area::ScrollArea` per view that scrolls. Bind the outer element with `control` and the scrolling one with `view`, then place `bars` above both.
- Retain an `Entity<input::Editor>` across renders to preserve selection, composition and undo history.
- Use `Editor::new` for one line or `Editor::multiline` for text that wraps and scrolls. `input::Input` renders both. Give the div a height for a multiline editor.
- In a multiline editor, Enter adds a line. Ctrl+Enter, or Cmd+Enter on macOS, emits `Event::Submit`. Tab stays unhandled.
- `Input::masked` draws bullets and keeps the text from the clipboard and assistive technology. `Input::on_key` offers each key to a host first. Return `true` for the ones it takes. A key that belongs to a composition never reaches the host. `Editor::set_filter` refuses edits.
- Keep the entities of `number_input`, `otp_input`, `combobox` and `command` in the view and subscribe to their events. Keep a `listbox::Listbox` as a value.
- `combobox` and `command` need every row on each render. Call `sync` first, then bind the parts. Focus stays in the text while the arrow keys move the highlight, and the list scrolls to show it.
- A pointer that rests over a list changes nothing. Rows light when it moves.
- Keep `panels::Popup` and the menu and select models in the view. Recreating them during render loses the open state and focus handles.
- Share one `tooltip::Tooltip` across a view’s controls. Wrap each with `Tooltip::render` and a unique key. Hints open after a rest or at once on keyboard focus.
- Share one `hover_card::HoverCard` across a view’s triggers. Wrap each with `HoverCard::render` and a unique key. The card may hold links. Tab goes through them, and Escape returns focus to the trigger.
- For a drawer, give a dialog’s `panels::Surface` an `edge`. It slides from there. Bind the parts that drag it, such as its header, with `Popup::drag_area`.
- `toolbar::Toolbar::stops` gives a bar of controls one tab stop. Pass every control on each render and bind each one in the same order. Focus moves to a neighbor when its control is disabled.
- Keep a `resizable::Resizable` in the view. Call `layout` with the limits of the panes first, then bind each `pane`, `divider` and `handle`. Place the handles after the panes and make them wider than the line, so that they are easy to grab.
- Keep a `tree::Tree` and pass its items to `bind` on each render. It draws only the open rows and moves the highlight off a row that goes away.
- Keep a `table::Table` and call `layout` first. It returns the `Parts` to bind. The list builds only the visible rows, all of one height. Sort the rows by `Table::sort` before you pass their count.
- Keep a `slider::Slider` in the view. Bind the track with `control`, each thumb with `thumb`, and place thumbs with `fraction`. Set `set_inset` to half a thumb when thumbs stop at the ends of the track.
- Keep one `toast::Toasts` per window and mount `Toasts::render` once at its root. The builder returns a `Face` for each toast. Wrap its buttons in an element that stops mouse-down propagation, or pressing them starts a swipe.

## Validation

`field` re-exports the `leno::pattern::field` state machine. It decides when an error shows and which field to focus after a submit. Feed it from `input::Event` and pass the message to `Input::error`.

GPUI has no invalid or required state for assistive technology. `Input::required` and `Input::error` add “Required” and “Invalid: ” with the message to the accessible description. `input::describe` builds the same text for other controls.

## Menus and selects

`Dropdown::controlled(true)` leaves checked rows unchanged until you call `accept(&selection.path)`. Resolve the path before replacing the rows. For a select, pass the committed key to `Field::selected` on each render. Arrow navigation changes the highlight until the user commits.

Both triggers keep keyboard focus. GPUI draws the popup outside the trigger’s accessibility subtree, so the focused trigger temporarily reports the highlighted label as its description. The select’s accessible value stays on the committed option. A host shortcut can call `window.prevent_default()` during key capture to suppress popup navigation.

`Dropdown::bind_area` opens the same menu where a right click or a long press lands. The area takes a tab stop, and Shift+F10 or the menu key opens the menu at its corner.

Keep one `menubar::Menubar` per bar. Call `layout`, then `bind` with the rows of every menu. The application owns the checks, so change them in the handler and pass them back.

## Fields with a list

GPUI draws an open list outside the field’s accessibility subtree. The field carries a copy of the highlighted option as its active descendant, so assistive technology announces it. A text field can’t report which list it controls.

## Status and license

GPUI types are part of this API, so each release works with one GPUI version, now 0.3. Until 1.0, a new minor version such as 0.2 can break your code.

Apache-2.0. Some bindings adapt interaction patterns from UI SDK core and change them. UI SDK is copyright 2026 Vercel, Inc., under the Apache License 2.0. The package includes it as `LICENSE-ui-sdk`.
