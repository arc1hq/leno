# GPUI controls

Styled GPUI controls in the `ui` module of your app. The module re-exports the bindings as `primitives` and the shared theme as `theme`.

Run [`leno add`](https://leno.rs/docs/installation) with the names of the controls you want. The files it copies are yours to edit.

## Build a view

The switch updates a draft. Save is enabled while the draft differs from the saved value.

```rust
use gpui::{Context, Window, div, prelude::*, px};
use leno_gpui_ui::{ButtonKind, Controls, theme};

#[derive(Default)]
struct Settings {
    sync: bool,
    saved: bool,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = Controls::new(theme(false));
        div().flex().flex_col().items_start().gap(px(theme::SPACE.group))
            .child(controls.switch("sync", "Sync files", self.sync,
                cx.listener(|view, next: &bool, _, cx| {
                    view.sync = *next;
                    cx.notify();
                }),
            ))
            .child(controls.disabled(self.sync == self.saved).button(
                "save", "Save", ButtonKind::Primary,
                cx.listener(|view, _, _, cx| {
                    view.saved = view.sync;
                    cx.notify();
                }),
            ))
    }
}
```

## State across renders

Give each control a stable ID. Create these values once in the view and reuse them on every render.

| Control | View state |
| --- | --- |
| `Controls`, `RadioGroup` | Checked and pressed values or a selected radio key |
| `ToggleGroup` | A `toggle::Model` with the pressed keys |
| `SegmentedControl` | The selected key |
| `Input` | An `Entity<Editor>` and any `InputEvent` subscriptions |
| `Textarea` | An `Entity<Editor>` from `Editor::multiline` |
| `PasswordInput` | An `Entity<Editor>` and whether the password shows |
| `NumberInput` | An `Entity<number_input::Model>`, which holds the value |
| `OtpInput` | An `Entity<otp_input::Model>`, which holds the code |
| `DateInput`, `TimeInput` | An `Entity<date_input::Model>` or `Entity<time_input::Model>`, which holds the value |
| `DatePicker` | A `date_picker::Model`, and the value |
| `Calendar` | A `calendar::Model`, and the value |
| `FileInput` | A `file_input::Model`, and the files |
| `Composer` | A `composer::Model`, which holds the text, and the files |
| `Editable` | One `Entity<editable::Model>` for any number of texts |
| `TokenInput` | An `Entity<Editor>` with the text and its tokens |
| `TriggerMenu` | An `Entity<trigger_menu::Model>` beside the editor it follows |
| `Field` | None. Pass the message and the control on each render |
| `Tabs` | The selected tab key |
| `Select` | A `select::Model` and the selected option key |
| `Listbox` | A `listbox::Model`, which holds the chosen keys |
| `Combobox`, `Autocomplete` | An `Entity<combobox::Model>` with the text, the chosen keys and the open list |
| `Command`, `CommandDialog` | An `Entity<command::Model>` with the search text and whether the dialog is open |
| `Menu` | A `Dropdown` for the menu tree |
| `ContextMenu` | A `Dropdown` for the menu tree |
| `Menubar` | A `menubar::Model`, and the checks of its rows |
| `Panel` | A `Popup` for each popover, dialog or alert dialog |
| `Drawer` | A `Popup::dialog` |
| `Tooltip` | One `tooltip::Model` shared by the view’s controls |
| `HoverCard` | One `hover_card::Model` shared by the view’s triggers |
| `Collapsible` | Whether it is open |
| `Accordion` | An `accordion::Model` with the open keys |
| `ScrollArea` | A `scroll_area::Model` for each area |
| `Slider` | A `slider::Model`, which holds the values |
| `Rating`, `Pagination`, `Stepper` | The score, the page or the key of the current step |
| `ColorPicker` | An `Entity<color_picker::Model>`, which holds the color |
| `ImageCropper` | An `image_cropper::Model`, and the crop |
| `WheelPicker`, `WheelGroup` | A `wheel_picker::Model` for each wheel, which holds the selected option |
| `Carousel` | A `carousel::Model`, and the page |
| `Resizable` | A `resizable::Model`, which holds the share of each pane |
| `Tree` | A `tree::Model` with the open branches and the selected key |
| `Table` | A `table::Model` with the sort, the picked rows and the range of cells |
| `Sortable` | A `sortable::Model`, and the items in order |
| `Board` | A `board::Model`, and the cards of each column |
| `SwipeActions` | A `swipe_actions::Model`, and the rows |
| `WeekView` | A `week_view::Model`, and the events |
| `Canvas` | A `canvas::Model` with the view and the selection, and the items and links |
| `Timeline` | None. Pass the events on each render |
| `Toolbar` | None. Keep pressed values in the view |
| `Progress`, `Meter` | None. Pass the value on each render |
| `Spinner`, `Skeleton` | None |
| `Toaster` | One `Toasts` per window |

`Badge`, `Kbd`, `Separator`, `Avatar` and `AvatarGroup` keep no state. They take their ID from the place of the call, so chain `id` onto the ones you build in a loop.

Route unhandled Tab and Shift+Tab to `Window::focus_next` and `Window::focus_prev` at the view root.

Mount the `Toaster` once, as a child of the window’s root element. Its timers, F6 and window activation need no other wiring. See the [toast example](https://leno.rs/components/gpui/toast).

## Form fields

`Input`, `Textarea`, `PasswordInput`, `NumberInput`, `OtpInput`, `DateInput`, `TimeInput`, `DatePicker`, `FileInput`, `TokenInput`, `Combobox` and `Autocomplete` draw their own label, description and error. Wrap other controls in a `Field` for the same layout. A `Select` inside a `Field` needs the message too, so that it draws the invalid border.

An error replaces the description. An empty string clears it. `primitives::field` decides when to show one, as in the [field example](https://leno.rs/components/gpui/field).

## Theme

Use `theme(false)` for light mode or `theme(true)` for dark mode. To share a configuration with another renderer, pass a `leno-theme` palette or theme to `palette`. It converts colors to `gpui::Hsla` and preserves density, radii and motion settings.

```rust
use leno_gpui_ui::{Density, palette, theme::{Palette, RADIUS, Radii, Theme}};

let shared = Theme::new(Palette::new(true))
    .with_density(Density::Compact)
    .with_radii(Radii { md: 4.0, ..RADIUS })
    .with_motion_scale(0.0);

let style = palette(shared);
assert_eq!(style.control().radius, 4.0);
assert_eq!(style.motion_scale(), 0.0);
```

### Component sizes

`metrics` on the theme holds the size of every component. Change a field to resize that component throughout the view.

```rust
let mut style = leno_gpui_ui::theme(false);
style.metrics.slider.thumb = 16.0;
style.metrics.toast.width = 420.0;
style.metrics.regular.control.height = 36.0;
```

`regular` and `compact` apply at each density. Corners come from `radii`.

### Style one part

`style_` methods change one part of a control after Leno applies the default style. They take a closure over a style, like GPUI’s `hover`. Chain onto the element that `build` returns to change the outside.

```rust
use gpui::{App, IntoElement, Window, prelude::*, px};
use leno_gpui_ui::{Slider, Theme, slider::Model};

fn volume(style: Theme, model: &Model, window: &mut Window, cx: &mut App) -> impl IntoElement {
    Slider::new(style, "Volume")
        .style_range(|range| range.bg(style.success))
        .style_thumb(|thumb| thumb.rounded(px(3.)).bg(style.success))
        .build(model, window, cx)
}
```

| Control | Methods |
| --- | --- |
| `Input`, `Textarea`, `PasswordInput`, `NumberInput`, `DateInput`, `TimeInput`, `DatePicker`, `TokenInput` | `style_label`, `style_box`, `style_message` |
| `OtpInput` | The same, and `style_slot`. The box is the row of slots |
| `Combobox` | `style_label`, `style_box`, `style_message`, `style_list`, `style_option`, `style_chip` |
| `Autocomplete` | `style_label`, `style_box`, `style_message`, `style_list`, `style_option` |
| `TriggerMenu` | `style_list`, `style_option` |
| `Field` | `style_label`, `style_message` |
| `Select` | `style_trigger`, `style_list`, `style_option` |
| `Listbox` | `style_list`, `style_option` |
| `Command`, `CommandDialog` | `style_box` for the search field, `style_list`, `style_option` |
| `Menubar` | `style_trigger` |
| `Toolbar` | `style_item` |
| `HoverCard` | `style_card` |
| `Drawer` | `style_panel` |
| `Tree` | `style_row` |
| `Table` | `style_header`, `style_row`, `style_cell` |
| `Resizable` | `style_divider`, `style_grip` |
| `Slider` | `style_track`, `style_range`, `style_thumb` |
| `FileInput` | `style_label`, `style_box`, `style_message`, `style_file` |
| `Composer` | `style_box`, `style_message`, `style_file` |
| `Editable` | `style_box` |
| `Calendar` | `style_day` |
| `Rating` | `style_star` |
| `WheelPicker`, `WheelGroup` | `style_band` |
| `Carousel` | `style_view` |
| `Sortable` | `style_row` |
| `SwipeActions` | `style_row`, `style_action` |
| `Board` | `style_column`, `style_card` |
| `WeekView` | `style_heading`, `style_event` |
| `Canvas` | `style_item` |
| `Meter` | `style_track`, `style_bar` |
| `Toaster` | `style_card`, `style_title`, `style_description` |
| `Collapsible`, `Accordion` | `style_trigger`, `style_panel` |
| `ScrollArea` | `style_thumb` |
| `Badge` | `style_label`, `style_icon` |
| `Avatar` | `style_fallback` |
| `Kbd` | `style_key` |

- `Controls` needs no methods for buttons and toggles. Text styles chained onto the returned button reach its label, and you supply the icon.
- Your colors replace the resting ones and those that show an invalid or focused state. Hover colors come from the theme.
- `shadow` replaces every shadow on the part, including the focus ring on an input’s box.
- Set sizes that place other parts, such as the thumbs of sliders and scroll areas or the rows of tables and trees, in `metrics`.
