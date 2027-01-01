# Rune UI

Styled Rune controls in the `ui` module of your app. Keep values, editors and popup models in application state. Give each interactive element a stable, unique key.

Run [`leno add`](https://leno.rs/docs/installation) with the names of the controls you want. The files it copies are yours to edit.

## Build a view

Save is enabled when `sync` differs from `saved`.

```rust
use leno_rune_ui::{ButtonKind, Controls, Density, theme};
use rune::{Cx, El, col};

#[derive(Default)]
struct Settings {
    sync: bool,
    saved: bool,
}

fn view(state: &Settings, _: &mut Cx<Settings>) -> El {
    let controls = Controls::new(theme(false)).density(Density::Regular);
    col().items_start().gap(theme::SPACE.group)
        .child(controls.switch("sync", "Sync files", state.sync,
            |s: &mut Settings, value, _| s.sync = value))
        .child(controls.disabled(state.sync == state.saved).button(
            "save", "Save", ButtonKind::Primary,
            |s: &mut Settings, _| s.saved = s.sync,
        ))
}
```

## Controls

| Module | Root exports | Use |
| --- | --- | --- |
| `button` | `Controls`, `ButtonKind`, `ButtonSize` | Buttons that run an action |
| `button_group` | `Controls` | Buttons joined in one row |
| `checkbox` | `Controls`, `checkbox_group` | Checkboxes, alone or stacked |
| `radio` | `Controls`, `radio_group` | One choice from a few |
| `switch` | `Controls` | A setting that is on or off |
| `toggle` | `Controls`, `ToggleGroup` | Toggles, alone or with one Tab stop and a model |
| `segmented_control` | `SegmentedControl` | One choice from a few, in a single row |
| `field` | `Field` | A label and an error around a control |
| `input` | `Input` | One line of text |
| `textarea` | `Textarea` | Several lines of text |
| `tabs` | `Tabs` | One panel at a time under a list of tabs |
| `password_input` | `PasswordInput` | A secret with a button that shows it |
| `number_input` | `NumberInput` | A number within limits, with step buttons |
| `otp_input` | `OtpInput` | A short code, one slot per character |
| `date_input` | `DateInput` | A date, a date with a time, or a range, typed in parts |
| `time_input` | `TimeInput` | A time of day on a 12 or 24 hour clock |
| `date_picker` | `DatePicker` | A date or a range from a calendar, or typed |
| `calendar` | `Calendar` | One day, several days or a range from months in the page |
| `file_input` | `FileInput`, `FileItem` | Files from a dialog, a drop or the clipboard |
| `composer` | `Composer` | The box for a message, with files and a send button |
| `token_input` | `TokenInput` | Text with people, files or tags that act as one piece |
| `editable` | `Editable` | Text that becomes a field where it stands |
| `select` | `Select` | Single selection with typeahead |
| `listbox` | `Listbox` | One or several choices from a list in the page |
| `combobox` | `Combobox` | One or several choices from a list you search |
| `autocomplete` | `Autocomplete` | Free text with suggestions |
| `command` | `Command`, `CommandDialog` | Commands you search and run |
| `trigger_menu` | `TriggerMenu` | Suggestions at the caret after `@`, `/` or another trigger |
| `dropdown` | `Menu`, `dropdown` | A menu that opens from a button |
| `popover` | `Panel`, `popover` | An anchored panel that leaves the page usable |
| `dialog` | `Panel`, `dialog` | A modal with one close action |
| `alert_dialog` | `Panel`, `alert_dialog` | A modal that asks for a decision |
| `drawer` | `Drawer` | A panel that slides in from an edge of the window |
| `context_menu` | `ContextMenu` | Actions that open at the pointer |
| `menubar` | `Menubar` | The menus of a window in one row |
| `toolbar` | `Toolbar` | Buttons and toggles that share one Tab stop |
| `pagination` | `Pagination` | Pages of results |
| `stepper` | `Stepper` | The steps of a task, such as a checkout |
| `tooltip` | `Tooltip` | Short hints on hover and keyboard focus |
| `hover_card` | `HoverCard` | More about a link or person, on hover and keyboard focus |
| `collapsible` | `Collapsible` | One titled panel that opens and closes |
| `accordion` | `Accordion` | A list of titled panels |
| `tree` | `Tree` | Nested items, such as files in folders |
| `table` | `Table` | Rows and columns that sort, with rows or cells to select |
| `timeline` | `Timeline` | Dated events in order |
| `sortable` | `Sortable` | Items that people put in order |
| `board` | `Board` | Cards that people move between columns |
| `swipe_actions` | `SwipeActions` | Rows that slide aside to show buttons |
| `week_view` | `WeekView` | Events on the days of a week |
| `canvas` | `Canvas` | A surface to pan and zoom, with items to arrange and link |
| `carousel` | `Carousel` | Slides that people move through |
| `resizable` | `Resizable` | Panes with dividers that move |
| `scroll_area` | `ScrollArea` | Content that scrolls under thin bars |
| `slider` | `Slider` | One value or a range on a track |
| `rating` | `Rating` | A score in stars |
| `wheel_picker` | `WheelPicker`, `WheelGroup` | Wheels of options, such as hours and minutes |
| `color_picker` | `ColorPicker` | A color by dragging, typing or a preset |
| `image_cropper` | `ImageCropper` | The part of an image to keep |
| `progress` | `Progress` | How far along work is, or that it is running |
| `meter` | `Meter` | A measurement within a known range |
| `spinner` | `Spinner` | Work of unknown length in a small space |
| `skeleton` | `Skeleton` | The shape of content that is still loading |
| `toast` | `Toast`, `Toaster`, `Toasts` | Brief messages stacked in the bottom right corner |
| `badge` | `Badge` | A short status or count |
| `avatar` | `Avatar`, `AvatarGroup` | People as pictures or initials |
| `kbd` | `Kbd` | The keys of a shortcut |
| `separator` | `Separator` | A line between groups of content |

`Controls`, `Panel`, `Menu`, `Select`, `Tabs` and the text fields accept `.density(Density::Compact)`, `.density(Density::Regular)` or `.compact(bool)`.

## State updates

- Checkboxes, switches, toggles, collapsibles, segmented controls and tabs propose values. Ignore a proposal to reject it.
- Toggle groups and accordions send the pressed key. Pass it to `toggle::Model::on` or `accordion::Model::on` to accept it.
- `scroll_area::Model` updates itself while its area scrolls. Keep one per area, and do not share it between two.
- `select::update` returns a committed index. Map it to a stable key immediately. Call `select::reconcile` after filtering or reordering options.
- Listboxes, comboboxes, autocompletes and commands take rows with string keys. Pass each input and the same rows to the model’s `on`. It returns whether the choice or text changed, or the command to run.
- Number, code and password fields write to the state that `get` or `edit` returns. The handler hears of settled numbers and complete codes.
- Send `Input::RowsChanged` when the rows of an open combobox or command change on their own, such as when a server answers.
- To load those rows, keep an `async_options::AsyncOptions` beside the model and pass it to the model’s `poll` from the poll hook. Send `Input::RowsChanged` when it returns true.
- Dropdowns update checked rows automatically. For validation, use `dropdown(id, rows).controlled(true)`. Call `dropdown.accept(path)` once per approved change. Resolve paths to application keys before async work or row replacement.
- `menubar::Model` holds what is open. The checks and rows of its menus stay in app state, so change them when a row is chosen.
- Pass every event of a tree or a group of panes to the model’s `on`. It returns whether the selection changed, or whether a new layout is worth saving.
- Tables tell you what changed. Sort your rows on `Change::Sort`, and read `picked` or `range` from the model for the rest.
- Sliders change their model while dragging. `slider::Model::on` returns `true` once per finished change.
- Calendars, date pickers, color pickers and wheels work the same way. Their model holds the value, and its `on` returns `true` when there is a new one to read.
- `rating::Model::on` returns the new score, and `editable::Model::on` the text to save. You keep both.
- Pagination, steppers and carousels send the page or step that someone wants. Store it to go there.
- Sortables, boards, week views, canvases, image croppers and `Tree::build_reorder` only propose a change. Apply it to your data, or what moved goes back.

## Validation

Text fields, from `Input` to `Combobox`, take a description, an error and a required flag. Wrap other controls in a `Field` built with the same key. Decide when an error shows with `leno_rune::field::Form` and pass an empty string while the value is valid. See the [field example](https://leno.rs/components/rune/field) for a complete form.

## Overlays

Wrap the window content in one `overlay::root` so floating panels render above adjacent controls.

```rust
use leno_rune::overlay;
use rune::{El, col};

fn root(content: El) -> El {
    overlay::root(col().w_full().h_full().child(content))
}
```

Close a combobox or autocomplete with its model’s `close` when you disable it. Keep one `command::Palette` per window and toggle it from `App::on_key_capture`, so the shortcut works wherever focus is. See the [command example](https://leno.rs/components/rune/command).

Store one `tooltip::Model` per view and pass it to every `Tooltip` there. Call `Model::poll` from Rune’s poll hook, or hints open only on keyboard focus. See the [tooltip example](https://leno.rs/components/rune/tooltip).

Store one `hover_card::Model` per view in the same way, and poll it too. Without the poll its cards never open. See the [hover card example](https://leno.rs/components/rune/hover-card).

Store one `Toasts` per window and mount its `Toaster` last in the overlay root. Call `Toasts::poll` from the poll hook, or toasts never close. Call `Toasts::jump` from `App::on_key_capture` so F6 reaches them, and `Toasts::window` from `App::on_focus` so timers wait while the window is in the background. See the [toast example](https://leno.rs/components/rune/toast).

Mount a `TriggerMenu` in the overlay root even while it is closed, and give it what `Cx::caret` returns for the key of its field. See the [trigger menu example](https://leno.rs/components/rune/trigger-menu).

Boards, carousels and swipe actions are no overlays, but their `Model::poll` needs the poll hook too. Without it, slides do not move and an unsaved card does not go back.

## Customization

Use `theme(false)` for light mode and `theme(true)` for dark mode. Convert a custom `theme::Palette` to Rune colors with `palette`. Resize components through the theme’s `metrics`, and change one part of a control with its `style_` methods. See `styling`. For custom controls, use the unstyled bindings in `leno_rune`.
