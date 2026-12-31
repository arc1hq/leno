# Theming

`theme(false)` returns the light theme and `theme(true)` the dark theme. Share one theme across a view.

## Surfaces

Use `bg` for the page, `surface` for panels, `ink` for labels and `muted` for supporting text.

```rust
use leno_rune_ui::theme::{RADIUS, SPACE};
use rune::{El, col, el, text};

fn settings(dark: bool) -> El {
    let colors = leno_rune_ui::theme(dark);
    let panel = col()
        .padding(SPACE.card)
        .gap(SPACE.stack)
        .radius(RADIUS.lg)
        .fill(colors.surface)
        .border(1.0, colors.border)
        .child(el().size(24.0, 3.0).fill(colors.accent).a11y_hidden())
        .child(text("Notifications").color(colors.ink))
        .child(text("Choose which updates to receive.").color(colors.muted));

    col().padding(SPACE.section).fill(colors.bg).child(panel)
}

let _ = settings(false);
```

## Accent and focus

A checked box uses `accent` and `accent_hover` for its fills. Keep the `on_accent` mark legible on both.

```rust
use leno_rune_ui::{Theme, palette};
use leno_rune_ui::theme::{Color, Palette};

fn blue_theme(dark: bool) -> Theme {
    let (fill, hover, mark) = if dark {
        (0x93_c5_fd, 0xbf_db_fe, 0x17_25_54)
    } else {
        (0x1d_4e_d8, 0x1e_40_af, 0xff_ff_ff)
    };
    let accent = Color::srgb(fill);
    palette(Palette::new(dark)
        .with_accent(accent, Color::srgb(hover), Color::srgb(mark))
        .with_focus(accent, accent.alpha(0.20)))
}

let _ = blue_theme(true);
```

- Replace `theme(dark)` with `blue_theme(dark)` to apply the palette. `with_accent` sets the primary button’s gradient top to the hover fill. Override `primary_top` afterward.
- `with_focus` sets `focus`, `field_focus` and `field_ring`. Changing `focus` alone leaves the field border and halo unchanged.
- `Color::srgb` accepts `0xRRGGBB`. `.alpha()` replaces opacity. Preserve transparency for `border`, `hover` and `scrim` until compositing.

## Density

Set density, corners and motion once per view. A control’s `.density(...)` overrides the view default.

```rust
use leno_rune_ui::{Controls, Density, palette};
use leno_rune_ui::theme::{Palette, RADIUS, Radii, Theme};

let style = Theme::new(Palette::new(false))
    .with_density(Density::Compact)
    .with_radii(Radii { md: 4.0, lg: 6.0, ..RADIUS })
    .with_motion_scale(0.75);
let view = palette(style);
let controls = Controls::new(view);
assert_eq!(view.control().radius, 4.0);
```

Use `.with_motion_scale(0.0)` to disable built-in transitions. Tab indicators take at most 230 ms. Explicit popup transitions keep their own timing.

## Component sizes

`metrics` on the theme holds the size of every component. Change a field to resize that component throughout the view.

```rust
let mut style = leno_rune_ui::theme(false);
style.metrics.slider.thumb = 16.0;
style.metrics.toast.width = 420.0;
style.metrics.regular.control.height = 36.0;
```

`regular` and `compact` apply at each density. Corners come from `radii`.

## Style one part

`style_` methods change one part of a control after Leno applies the default style. Chain onto the element that `build` returns to change the outside.

```rust
use leno_rune_ui::{Slider, Theme, slider::{Event, Model}};
use rune::{El, Tx};

struct App { volume: Model }

fn volume(style: Theme, app: &App) -> El {
    Slider::new(style, "Volume")
        .style_range(&|range| range.fill(style.success))
        .style_thumb(&|thumb| thumb.radius(3.0).fill(style.success))
        .build(&app.volume, |app: &mut App, event: Event, tx: &mut Tx| {
            app.volume.on(event, tx);
        })
}
```

| Control | Methods |
| --- | --- |
| `Controls` | `style_label`, `style_icon`, for buttons and toggles |
| `Input`, `Textarea` | `style_label`, `style_box`, `style_message` |
| `PasswordInput`, `NumberInput` | `style_label`, `style_box`, `style_message` |
| `OtpInput` | `style_label`, `style_slot`, `style_message` |
| `Field` | `style_label`, `style_message` |
| `Select` | `style_trigger`, `style_list`, `style_option` |
| `Listbox` | `style_list`, `style_option` |
| `Combobox` | `style_label`, `style_box`, `style_chip`, `style_list`, `style_option`, `style_message` |
| `Autocomplete` | `style_label`, `style_box`, `style_list`, `style_option`, `style_message` |
| `Command` | `style_box`, `style_list`, `style_option` |
| `Slider` | `style_track`, `style_range`, `style_thumb` |
| `Meter` | `style_track`, `style_bar` |
| `Toaster` | `style_card`, `style_title`, `style_description` |
| `Collapsible`, `Accordion` | `style_trigger`, `style_panel` |
| `ScrollArea` | `style_thumb` |
| `HoverCard` | `style_card` |
| `Drawer` | `style_panel`, `style_surface`, `style_handle` |
| `Menubar` | `style_trigger` |
| `Resizable` | `style_divider`, `style_grip` |
| `Tree` | `style_row` |
| `Table` | `style_header`, `style_row`, `style_cell` |
| `Badge` | `style_label`, `style_icon` |
| `Avatar` | `style_fallback` |
| `Kbd` | `style_key` |

- A part arrives in its current state, such as an invalid box with a red border. Check the state before you replace a color that shows it.
- Rune adds shadows to the ones already there. To remove one, make its color transparent in the theme you pass to that control.
- Set sizes that place other parts, such as the thumbs of sliders and scroll areas, in `metrics`.
- Table rows are built while you scroll, so the functions you pass to a `Table` own what they use. Add `move` to a closure that reads the theme.
- The slider’s track clips the range. Set `clip_corners` together with `radius` to change its ends.

## Custom controls

Match a badge to the adjacent input with `Theme::control`. Use `TYPE` for font size, weight, line height and tracking.

```rust
use leno_rune_ui::Theme;
use leno_rune_ui::theme::TYPE;
use rune::{El, TextStyle, row, text};

fn status(colors: Theme) -> El {
    let control = colors.control();
    let font = TYPE.body;
    let style = TextStyle::new(font.size, font.weight)
        .lh(font.line_height)
        .tracking(font.tracking);

    row()
        .h(control.height)
        .px(control.padding)
        .radius(control.radius)
        .center_y()
        .fill(colors.soft)
        .child(text("Saved").font(style).color(colors.ink))
}

let _ = status(leno_rune_ui::theme(false));
```

For an interactive badge, add a Rune binding and leave room for the focus ring.

## Tab indicators

Tabs default to an underline. `TabVariant::Pill` slides the background behind stationary labels. The selected key and panel update immediately.

```rust
use leno_rune_ui::{TabVariant, Tabs};

let tabs = Tabs::new("sample", "Sample view")
    .variant(TabVariant::Pill)
    .tab("front", "Front")
    .tab("back", "Back");
```

Keep tab keys stable. The track uses `tab_track` and `tab_inset`. The pill uses `key_surface`, `tab_edge` and `tab_drop`.

## Nested corners

For concentric corners, `inner_radius` subtracts the inset from the outer radius in logical pixels and clamps the result to zero.

```rust
use leno_rune_ui::theme::{RADIUS, SPACE, inner_radius};

let panel = RADIUS.xl;
let padding = SPACE.inline;
let row = inner_radius(panel, padding);
assert_eq!(row + padding, panel);
assert_eq!(inner_radius(panel, SPACE.card), 0.0);
```

## Visual checks

- Verify checkmark contrast on hover in both color schemes.
- Tab into an input and check the ring and focused border while typing.
- Test long labels at compact density and check for clipped focus rings.
