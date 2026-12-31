## API reference

| Call | Effect |
| --- | --- |
| [`Progress::new`](./api/leno_gpui_ui/progress/struct.Progress.html#method.new) | Pass the theme, an accessible name and the value. `None` means the amount is unknown. |
| [`Progress::range`](./api/leno_gpui_ui/progress/struct.Progress.html#method.range) | Set the lowest and highest value. The default is 0 to 100. |
| [`Progress::label`](./api/leno_gpui_ui/progress/struct.Progress.html#method.label) | Show the name and value above the track. |
| [`Progress::format`](./api/leno_gpui_ui/progress/struct.Progress.html#method.format) | Replace the percentage with your own text. |
| [`Progress::build`](./api/leno_gpui_ui/progress/struct.Progress.html#method.build) | Pass an ID that stays the same across renders, so the bar eases between values. |

[Core pattern](./api/leno/pattern/progress/index.html)

## Styling

The track fills with `well` and the bar with `accent`. An unknown amount sweeps, or pulses with reduced motion.

## Accessibility

The bar reports its range and value. It has no value while the amount is unknown.
