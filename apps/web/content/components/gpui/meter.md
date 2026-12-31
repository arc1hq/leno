## API reference

| Call | Effect |
| --- | --- |
| [`Meter::new`](./api/leno_gpui_ui/meter/struct.Meter.html#method.new) | Takes the theme, an accessible name and the value. |
| [`Meter::range`](./api/leno_gpui_ui/meter/struct.Meter.html#method.range) | Sets the lowest and highest value. The default is 0 to 100. |
| [`Meter::label`](./api/leno_gpui_ui/meter/struct.Meter.html#method.label) | Shows the name and value above the track. |
| [`Meter::format`](./api/leno_gpui_ui/meter/struct.Meter.html#method.format) | Replaces the percentage with your own text. |
| [`Meter::style_bar`](./api/leno_gpui_ui/meter/struct.Meter.html#method.style_bar) | Restyles the bar, for example to warn about a low battery. |
| [`Meter::build`](./api/leno_gpui_ui/meter/struct.Meter.html#method.build) | Returns the meter. |

[GPUI bindings](./api/leno_gpui/gauge/index.html)

## Styling

The track fills with `well` and the bar with `accent`. Use `style_track` and `style_bar` to restyle them.

## Accessibility

The meter reports its range, value and text. Do not rely on color alone to show a warning. Use [Progress](./components/gpui/progress) for work that finishes.
