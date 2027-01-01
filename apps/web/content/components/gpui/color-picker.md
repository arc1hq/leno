## API reference

| Call | Effect |
| --- | --- |
| [`ColorPicker::new`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.new) | Takes the theme and an accessible name. |
| [`ColorPicker::opacity`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.opacity) | Adds a slider for opacity. Without it, a typed opacity is dropped. |
| [`ColorPicker::swatches`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.swatches) | Offers preset colors, each with a name. |
| [`ColorPicker::format`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.format) | Writes the text as `Format::Hex`, `Rgb`, `Hsl` or `Oklch`. |
| [`ColorPicker::disabled`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.disabled) | Blocks every control. |
| [`ColorPicker::rtl`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.rtl) | Mirrors the picker for right-to-left text. |
| [`ColorPicker::density`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.density) | Sets the density for this picker. |
| [`ColorPicker::build`](./api/leno_gpui_ui/color_picker/struct.ColorPicker.html#method.build) | Takes an `Entity<color_picker::Model>`. Subscribe to it for `Event::Change` while a color moves and `Event::Commit` when it settles. |
| [`Model::color`](./api/leno_gpui_ui/color_picker/struct.Model.html#method.color) | Returns the color. |
| [`Model::set`](./api/leno_gpui_ui/color_picker/struct.Model.html#method.set) | Replaces the color without an event. Call it from your handler to refuse or adjust one. |

People can type a color in any of these formats, or by its CSS name. [`Color`](./api/leno/util/color/struct.Color.html) reads and writes them too.

[GPUI bindings](./api/leno_gpui/area/index.html)

## Styling

The picker fills its container's width. Change the height of the square and the size of its thumb and presets in `metrics.color_picker`.

## Accessibility

The square, each slider, the text and the presets are separate controls with their own names and values. Presets are radio buttons, so give each a name that says its color. A text that is no color shows a message and is read out.
