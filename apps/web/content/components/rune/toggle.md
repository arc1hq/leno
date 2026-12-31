## API reference

| Call | Effect |
| --- | --- |
| [`Controls::toggle`](./api/leno_rune_ui/controls/struct.Controls.html#method.toggle) | Takes a name, whether it is pressed, and a handler that receives the proposed value. |
| [`Controls::toggle_with_icon`](./api/leno_rune_ui/controls/struct.Controls.html#method.toggle_with_icon) | Places an icon before the name. |
| [`ToggleGroup::new`](./api/leno_rune_ui/toggle/struct.ToggleGroup.html#method.new) | Creates a group with an accessible name. |
| [`ToggleGroup::item`](./api/leno_rune_ui/toggle/struct.ToggleGroup.html#method.item) | Adds a button with a unique key. |
| [`ToggleGroup::item_enabled`](./api/leno_rune_ui/toggle/struct.ToggleGroup.html#method.item_enabled) | Pass `false` to block one button. |
| [`ToggleGroup::size`](./api/leno_rune_ui/toggle/struct.ToggleGroup.html#method.size) | Sets the size of every button. |
| [`ToggleGroup::build`](./api/leno_rune_ui/toggle/struct.ToggleGroup.html#method.build) | Takes a `toggle::Model` and a handler that receives the pressed key. Call `Model::on` to accept it. |

A model from `Model::single` keeps one button pressed at most. `Model::multiple` lets any number stay pressed.

## Styling

A toggle is bare at rest and fills with `pressed` when on. It follows `button_size`.

## Accessibility

Each toggle is a button that reports whether it is pressed, so keep its name the same in both states. A group has one Tab stop, and arrow keys move focus without pressing.
