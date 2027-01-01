# Color

Read, convert and write sRGB colors, and keep a hue that no longer shows.

## Edit one part of a color

`Color` holds hue, saturation, brightness and opacity. A gray has no hue to show, but the value remembers it, so dragging back from gray returns to the same color.

```rust
use leno::util::color::{Color, Format};

let blue = Color::packed(0x3b_82_f6);
let gray = blue.with_saturation(0.0);
assert_eq!(gray.format(Format::Hex), "#f6f6f6");
assert_eq!(gray.with_saturation(blue.saturation()), blue);
```

Text holds no such memory, and neither does a color saved as `#rrggbb`. Pass the last color to `keeping` after reading a new one.

```rust
use leno::util::color::Color;

let last = Color::packed(0x3b_82_f6);
let typed = Color::parse("#808080").unwrap().keeping(last);
assert_eq!(typed.hue(), last.hue());
```

## Read and write text

`Color::parse` takes hex with 3, 4, 6 or 8 digits, a CSS color name, and `rgb()`, `hsl()` and `oklch()` with commas or spaces. It returns `None` for anything else, so keep what was typed and say what is wrong.

```rust
use leno::util::color::{Color, Format};

let half = Color::parse("rgb(255 0 0 / 50%)").unwrap();
assert_eq!(half.format(Format::Hex), "#ff000080");
assert_eq!(half.format(Format::Hsl), "hsl(0 100% 50% / 0.5)");
assert_eq!(Color::parse("reddish"), None);
```

## Check text on a background

```rust
use leno::util::color::Color;

let paper = Color::WHITE;
assert!(Color::packed(0x76_76_76).contrast(paper) >= 4.5);
assert!(Color::packed(0x8a_8a_8a).contrast(paper) < 4.5);
```

| API | Use |
| --- | --- |
| `rgb`, `packed`, `hsv`, `hsl`, `oklch` | Make a color. Values out of range are clamped. |
| `to_rgb`, `to_packed`, `to_hsl`, `to_oklch` | Hand it to a renderer or show its channels. |
| `with_hue`, `with_saturation`, `with_brightness`, `with_alpha` | Change one part and keep the others. |
| `looks_like` | Find the swatch that is selected. `==` also compares a hidden hue. |
| `contrast`, `luminance` | Choose a readable text color. |
