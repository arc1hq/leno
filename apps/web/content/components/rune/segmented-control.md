## API reference

| Call | Effect |
| --- | --- |
| [`SegmentedControl::new`](./api/leno_rune_ui/segmented_control/struct.SegmentedControl.html#method.new) | Creates the control with an accessible name. |
| [`option`](./api/leno_rune_ui/segmented_control/struct.SegmentedControl.html#method.option) | Adds an option with a unique key. |
| [`option_enabled`](./api/leno_rune_ui/segmented_control/struct.SegmentedControl.html#method.option_enabled) | Pass `false` to skip an option. |
| [`disabled`](./api/leno_rune_ui/segmented_control/struct.SegmentedControl.html#method.disabled) | Blocks the whole control. |
| [`build`](./api/leno_rune_ui/segmented_control/struct.SegmentedControl.html#method.build) | Takes the selected key and a handler that receives the chosen one. |

## Styling

Segments share one width inside a `tab_track` well. The raised pill glides to the choice, or jumps with motion off.

## Accessibility

The control is a radio group with one Tab stop. Arrow keys move focus and the choice together. Use [Tabs](./components/rune/tabs) when each option has its own panel.
