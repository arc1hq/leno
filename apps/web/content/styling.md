# Theming

Rune and GPUI share colors, density, corner radii and motion through `leno-theme`. Each renderer converts the palette to its own color type.

## Shared theme

`leno init` puts a small `theme.rs` in your `ui` folder. Edit it to change colors and sizes for every control.

Use `theme(false)` for light mode or `theme(true)` for dark mode. For custom colors, pass a [`Palette`](./api/leno_theme/struct.Palette.html) or [`Theme`](./api/leno_theme/struct.Theme.html) to the `palette` function in your `ui` module.

## GPUI controls

This compact theme uses a 4 px control radius and disables transitions. Pass `style` to [`Controls::new`](./api/leno_gpui_ui/controls/struct.Controls.html#method.new). For custom elements, [`typography`](./api/leno_gpui_ui/fn.typography.html) sets text metrics and [`ring`](./api/leno_gpui_ui/fn.ring.html) draws a focus outline without changing layout.

{{gpui}}
