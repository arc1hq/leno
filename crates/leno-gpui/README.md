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
- `Editor::set_return_submits` lets plain Enter submit instead, and Shift+Enter add a line. `Input::grows` makes the field as tall as its text, between the heights you set.
- An editor can hold people, files or tags as tokens that act as one piece. Give `Input::tokens` their look, and use `Editor::value` and `Editor::set_value` for text with tokens.
- `Input::masked` draws bullets and keeps the text from the clipboard and assistive technology. `Input::on_key` offers each key to a host first. Return `true` for the ones it takes. A key that belongs to a composition never reaches the host. `Editor::set_filter` refuses edits.
- Keep the entities of `number_input`, `otp_input`, `combobox` and `command` in the view and subscribe to their events. Keep a `listbox::Listbox` as a value.
- `combobox` and `command` need every row on each render. Call `sync` first, then bind the parts. Focus stays in the text while the arrow keys move the highlight, and the list scrolls to show it.
- To load their options, keep an `async_options::AsyncOptions` entity and pass it to `set_source`. Build the rows from its state and pass them through `Notice::rows`, which offers a retry when loading fails.
- Keep a `trigger_menu::TriggerMenu` entity beside the editor it follows and subscribe to it. Call `sync` with the rows for the trigger in `active`, then show `popup` after the field. Write a choice with `insert`.
- Keep one `inline_edit::InlineEdit` entity for a whole list. Bind each text with `display`, put `field` in its place while `is_editing`, and store the text from `Save`.
- A pointer that rests over a list changes nothing. Rows light when it moves.
- Keep `panels::Popup` and the menu and select models in the view. Recreating them during render loses the open state and focus handles.
- Share one `tooltip::Tooltip` across a view’s controls. Wrap each with `Tooltip::render` and a unique key. Hints open after a rest or at once on keyboard focus.
- Share one `hover_card::HoverCard` across a view’s triggers. Wrap each with `HoverCard::render` and a unique key. The card may hold links. Tab goes through them, and Escape returns focus to the trigger.
- For a drawer, give a dialog’s `panels::Surface` an `edge`. It slides from there. Bind the parts that drag it, such as its header, with `Popup::drag_area`.
- `Surface::snaps` lets a drawer rest at several sizes. Let its body fill the panel, track `Popup::snap_scroll` on the part that scrolls, and bind a `Popup::snap_handle` for the keyboard.
- `toolbar::Toolbar::stops` gives a bar of controls one tab stop. Pass every control on each render and bind each one in the same order. Focus moves to a neighbor when its control is disabled.
- Keep a `resizable::Resizable` in the view. Call `layout` with the limits of the panes first, then bind each `pane`, `divider` and `handle`. Place the handles after the panes and make them wider than the line, so that they are easy to grab.
- Keep a `tree::Tree` and pass its items to `bind` on each render. It draws only the open rows and moves the highlight off a row that goes away.
- `Tree::bind_reorder` also lets people move the rows. Apply each `Moved` to your items. Draw the place with `target`.
- Keep a `table::Table` and call `layout` first. It returns the `Parts` to bind. The list builds only the visible rows, all of one height. Sort the rows by `Table::sort` before you pass their count.
- Keep a `slider::Slider` in the view. Bind the track with `control`, each thumb with `thumb`, and place thumbs with `fraction`. Set `set_inset` to half a thumb when thumbs stop at the ends of the track.
- Keep an `area::Area` for one thumb that moves on two axes. Bind the surface with `control`, the `thumb` with a text that says both numbers, and place it at `position`.
- `rating::bind` returns the score to draw. Bind the row of stars with `control` and draw each star by `fill`.
- Keep a `wheel_picker::WheelPicker` for each wheel and bind it with `control`. Put wheels that belong together in a `group`.
- `pagination::bind`, `stepper::bind` and `timeline::bind` take your state on each render and return the parts to bind. They keep no page or step of their own.
- Keep a `carousel::Carousel` and call `bind` on each render. Bind the `region`, the `viewport` and the buttons. The application owns the page and can refuse a turn.
- Keep one `toast::Toasts` per window and mount `Toasts::render` once at its root. The builder returns a `Face` for each toast. Wrap its buttons in an element that stops mouse-down propagation, or pressing them starts a swipe.

## Dates, files and messages

- Keep a `calendar::Calendar` in the view and the `Value` in the application. `layout` returns the parts to bind. Put the weeks of every month inside one `grid`.
- Keep a `date_field::DateField` entity for a date, a time or both, typed one part at a time. Call `configure` first, then draw `pieces` and bind each `segment`, the `control` and the box. `pair` joins a start and an end.
- Keep a `file_input::FileInput` and call `bind` with your rules and the keys of your files. Bind the drop `area`, the `choose` button and each `item`. The application keeps and uploads the files.
- Keep a `composer::Composer` and call `bind` on each render. Bind its `input`, `files` and `action`. Return from `on_send` whether you take the message. The text clears only then.
- Keep an `image_cropper::ImageCropper` in the view and the crop in your data. Call `layout`, then `bind` the surface, and draw at `image` and `frame`.

## Drag and arrange

The handlers only propose a change. What moved goes back unless the next render has it.

- Keep a `reorder::Reorder` for a list or grid. `bind` returns the list and its items, which you lay out. Apply each `Change` with `sort_to`.
- Keep a `transfer::Board` to move cards between columns. Bind what `layout` returns and save each `Event::Move`, or the cards go back after a second.
- Keep a `swipe_actions::SwipeActions` for rows that slide aside to show buttons. `bind` draws both. Return `false` from `on_action` to keep the buttons in view.
- Keep a `spans::Spans` for events, tasks or clips on tracks. Bind the `root`, each `surface` and every `span` that `layout` gives, and take each `Change` or return why not. `week` turns days and events into its sheets and spans.
- Keep a `canvas::Canvas` for items that people arrange, resize and link. Call `layout` with every item, `bind` the surface, and place the visible ones with `item`. Draw handles and ports without binding them.
- `viewport`, `movement`, `resize`, `lasso` and `connect` bind one behavior of a canvas each, for a surface of your own. Give a `lasso` another way to select with the keyboard.
- GPUI draws no element larger or smaller. Scale the content of an item on a canvas or viewport by its zoom.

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
