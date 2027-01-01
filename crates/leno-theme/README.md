# leno-theme

`leno-theme` defines renderer-independent palettes, typography, dimensions and motion. It supports `no_std` and has no dependencies. The host selects appearance and density.

```sh
cargo add leno-theme
```

The components that `leno add` copies into an app read their colors and sizes from it. To get those, start with `cargo install leno-cli` and `leno init`. See [leno.rs](https://leno.rs).

## Palette

Use `Palette::new(false)` for light mode or `Palette::new(true)` for dark mode. Convert colors with `map` when the palette changes.

```rust
use leno_theme::{Color, Palette};

let green = Color::srgb(0x18_4e_49);
let mut palette = Palette::default()
    .with_accent(green, Color::srgb(0x12_3c_38), Color::srgb(0xff_ff_ff))
    .with_focus(green, green.alpha(0.18));
palette.primary_top = Color::srgb(0x23_5f_57);

let paint = palette.map(|color| (color.rgb, color.alpha));
assert_eq!(paint.accent, (0x18_4e_49, 1.0));
assert_eq!(paint.on_accent, (0xff_ff_ff, 1.0));
assert_eq!(paint.scrim, (0, 0.10));
```

- `with_accent(fill, hover, foreground)` sets `primary_top` to `hover`. Override it afterward for a different gradient.
- `with_focus(border, halo)` sets `focus` and `field_focus` to `border`, and `field_ring` to `halo`.
- Colors store packed sRGB and separate opacity in `0..=1`. For linear rendering, decode sRGB before applying alpha.

## Control colors

| Control | Roles |
| --- | --- |
| Fields | Fill with `field`. Use `field_edge`, `field_hover` or `field_focus` for the border. Focus takes precedence over hover. When invalid, `field_error` replaces every border and `field_error_ring` replaces the halo. Write the message in `error`. |
| Checkboxes and radios | Use `choice_edge` and `choice_hover`. Draw `choice_shadow` behind the checkbox mark. |
| Tooltips | Write `on_tooltip` on `tooltip`. `metrics.tooltip` sizes the bubble. |
| Sliders and progress | Fill the track with `well` under an inset `groove` shadow, and the range with `accent`. The slider’s thumb is `thumb` with a `thumb_edge` border that darkens to `thumb_edge_hover`. |
| Toasts | Draw the card as a popup on `surface`. Color the leading icon with `success`, `error` or `muted`. |
| Toggles | A pressed toggle fills with `pressed`. |
| Skeletons | Pass a `sheen` over `soft`. |
| Scroll bars | Draw the thumb with `scroll_thumb`, or `scroll_thumb_hover` under the pointer. |
| Switches | Off uses `thumb` on `well`. On uses `on_accent` on `accent`. Both use `thumb_shadow`. |

## View settings

`Theme` carries a palette, control density, corner radii and a duration multiplier. Its `map` method converts colors and preserves the other settings.

```rust
use leno_theme::{Density, Palette, Theme};

let view = Theme::new(Palette::new(false))
    .with_density(Density::Compact)
    .with_motion_scale(0.0);
let paint = view.map(|color| (color.rgb, color.alpha));
assert_eq!(paint.control().height, 28.0);
assert_eq!(paint.motion_scale(), 0.0);
```

## Density

Lengths use logical pixels. Convert to physical pixels at render time. By default, regular controls use 14 px type with 20 px line height. Compact controls use 13 px type with 18 px line height.

`Theme::sizes()` returns the dimensions at the view’s density. Use `field` for the type in editors and selects, and `choice` for checkbox marks, radio dots, switch tracks and labels. `Theme::textarea_height(rows)` adds whole lines to the input height.

```rust
use leno_theme::{Density, FOCUS, Palette, RADIUS, Theme, inner_radius};

let view = Theme::new(Palette::default()).with_density(Density::Compact);
let button = view.control();
let top = (button.height - button.font.line_height) / 2.0;
assert_eq!(top, 5.0);
assert_eq!(inner_radius(RADIUS.xl, 4.0), button.radius);
assert_eq!(button.height + 2.0 * (FOCUS.width + FOCUS.offset), 34.0);
```

## Component sizes

`Theme::metrics` holds the size of every component. Change a field to resize that component throughout the view. `METRICS` holds the defaults.

```rust
use leno_theme::{Palette, Theme};

let mut view = Theme::new(Palette::default());
view.metrics.slider.thumb = 16.0;
view.metrics.toast.width = 420.0;
view.metrics.regular.control.height = 36.0;
assert_eq!(view.control().height, 36.0);
assert_eq!(view.metrics.slider.inset(), 8.0);
```

- `regular` and `compact` size controls, choices, menus, selects, code slots, stars and file inputs at each density. `button` holds the sizes that ignore density.
- Every other field sizes the component it names. `disclosure` sizes both collapsibles and accordions.
- Corners come from `radii`, not from `metrics`.

## Tokens

| Token | Role |
| --- | --- |
| `TYPE` | Size, weight, line height and tracking. The host supplies the font. |
| `SPACE`, `RADIUS` | Gaps, insets and corners. Use `inner_radius` for concentric corners. |
| `FOCUS`, `DISABLED` | Focus geometry and disabled opacity. The adapter controls focusability and activation. |
| `SHADOW` | Offset, blur and spread. Pair both popup layers with their palette colors. |
| `METRICS` | The default component sizes. Read a view’s own sizes from `Theme::metrics`. |
| `MOTION` | Spring response in seconds, bounce and scale endpoints. The host handles reduced motion and transform origins. |

Both adapters use `Theme::indicator_duration()` for tab transitions. The duration scales down with reduced motion and stays at or below `INDICATOR_DURATION` (230 ms).

Rune scales popups from the edge nearest the trigger using `MOTION.enter_scale`. GPUI fades them in place.

## Status and license

Until 1.0, a new minor version such as 0.2 can break your code or change how things look. Apache-2.0.
