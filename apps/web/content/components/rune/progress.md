## API reference

| Call | Effect |
| --- | --- |
| [`Progress::new`](./api/leno_rune_ui/progress/struct.Progress.html#method.new) | Takes the theme, an accessible name and the value. `None` means the amount is unknown. |
| [`range`](./api/leno_rune_ui/progress/struct.Progress.html#method.range) | Sets the lowest and highest value. The default is 0 to 100. |
| [`label`](./api/leno_rune_ui/progress/struct.Progress.html#method.label) | Shows the name and value above the track. |
| [`format`](./api/leno_rune_ui/progress/struct.Progress.html#method.format) | Replaces the percentage with your own text. |
| [`build`](./api/leno_rune_ui/progress/struct.Progress.html#method.build) | Returns the bar. Give it a key when several share a parent. |

[Core pattern](./api/leno/pattern/progress/index.html)

## Styling

The track fills with `well` and the bar with `accent`. The bar eases between values. An unknown amount sweeps, or pulses with reduced motion.

## Accessibility

The bar reports its range and value. It has no value while the amount is unknown, and it takes no focus.
