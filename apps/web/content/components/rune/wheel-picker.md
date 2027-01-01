## API reference

| Call | Effect |
| --- | --- |
| [`WheelPicker::new`](./api/leno_rune_ui/wheel_picker/struct.WheelPicker.html#method.new) | Takes the theme and a name. |
| [`rows`](./api/leno_rune_ui/wheel_picker/struct.WheelPicker.html#method.rows) | Sets how many options are in view. The default is 5. |
| [`build`](./api/leno_rune_ui/wheel_picker/struct.WheelPicker.html#method.build) | Takes a `wheel_picker::Model` and a handler, for a wheel by itself. |
| [`Model::on`](./api/leno_rune/wheel_picker/struct.WheelPicker.html#method.on) | Applies an event. Returns `true` once per finished change, so save then. |
| [`Model::looping`](./api/leno_rune/wheel_picker/struct.WheelPicker.html#method.looping) | Goes around from the last option to the first. This needs more options than are in view. |
| [`Model::set_disabled_options`](./api/leno_rune/wheel_picker/struct.WheelPicker.html#method.set_disabled_options) | Skips options. They stay in view. |
| [`Model::set_labels`](./api/leno_rune/wheel_picker/struct.WheelPicker.html#method.set_labels) | Replaces the options, such as the days when the month changes. |
| [`WheelGroup::wheel`](./api/leno_rune_ui/wheel_picker/struct.WheelGroup.html#method.wheel) | Adds a wheel to the others that set one value together. |
| [`WheelGroup::build`](./api/leno_rune_ui/wheel_picker/struct.WheelGroup.html#method.build) | Takes a key for the group. |

Give the picker a width. Wheels in a group share it equally.

## Styling

The band behind the chosen options uses `item_highlight`. Use `style_band` on a wheel or on the group to restyle it. Options fade toward the edges.

## Accessibility

Each wheel is a spin button that reads out the chosen option, and the group has a name. With reduced motion, a wheel jumps to its place.
