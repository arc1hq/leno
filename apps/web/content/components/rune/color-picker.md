## API reference

| Call | Effect |
| --- | --- |
| [`ColorPicker::new`](./api/leno_rune_ui/color_picker/struct.ColorPicker.html#method.new) | Takes the theme and an accessible name. |
| [`ColorPicker::opacity`](./api/leno_rune_ui/color_picker/struct.ColorPicker.html#method.opacity) | Adds a slider for opacity. Without it, a typed opacity is dropped. |
| [`ColorPicker::swatches`](./api/leno_rune_ui/color_picker/struct.ColorPicker.html#method.swatches) | Offers preset colors, each with a name. |
| [`ColorPicker::disabled`](./api/leno_rune_ui/color_picker/struct.ColorPicker.html#method.disabled) | Blocks every control. |
| [`ColorPicker::rtl`](./api/leno_rune_ui/color_picker/struct.ColorPicker.html#method.rtl) | Mirrors the picker for right-to-left text. |
| [`ColorPicker::density`](./api/leno_rune_ui/color_picker/struct.ColorPicker.html#method.density) | Sets the density for this picker. |
| [`ColorPicker::build`](./api/leno_rune_ui/color_picker/struct.ColorPicker.html#method.build) | Takes a `color_picker::Model`, a way to reach it in your state and a handler for its events. |
| [`Model::on`](./api/leno_rune_ui/color_picker/struct.Model.html#method.on) | Takes each event, and returns `true` when a changed color settles. A drag changes the color before that. |
| [`Model::set`](./api/leno_rune_ui/color_picker/struct.Model.html#method.set) | Replaces the color. Call it after `on` to refuse or adjust one. |
| [`Model::with_format`](./api/leno_rune_ui/color_picker/struct.Model.html#method.with_format) | Writes the text as `Format::Hex`, `Rgb`, `Hsl` or `Oklch`. |

People can type a color in any of these formats, or by its CSS name. [`Color`](./api/leno/util/color/struct.Color.html) reads and writes them too.

## Styling

The picker fills its container's width. Change the height of the square and the size of its thumb and presets in `metrics.color_picker`.

## Accessibility

The square, each slider, the text and the presets are separate controls with their own names and values. Presets are radio buttons, so give each a name that says its color. A text that is no color shows a message and is read out.
