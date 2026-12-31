## API reference

Persist one [`slider::Model`](./api/leno_rune/slider/struct.Slider.html) per slider in app state.

| Call | Effect |
| --- | --- |
| [`Slider::new`](./api/leno_rune_ui/slider/struct.Slider.html#method.new) | Takes the theme and an accessible name. |
| [`thumbs`](./api/leno_rune_ui/slider/struct.Slider.html#method.thumbs) | Names each thumb of a range. |
| [`value_text`](./api/leno_rune_ui/slider/struct.Slider.html#method.value_text) | Formats the value that assistive technology reads. |
| [`build`](./api/leno_rune_ui/slider/struct.Slider.html#method.build) | Binds the model and sends its events to your handler. |
| [`Model::on`](./api/leno_rune/slider/struct.Slider.html#method.on) | Applies an event. Returns `true` once per finished change, so save then. |

[`Steps`](./api/leno/pattern/slider/struct.Steps.html) sets the range, the step, the larger step and the gap between thumbs. Set `disabled`, `read_only`, `orientation` or `rtl` on the model.

## Styling

The track fills with `well` and the range with `accent`. The slider takes its parent’s width. Give a vertical slider’s parent a height.

## Accessibility

Each thumb is a slider with its own range, so a neighbor limits it. Name the thumbs of a range with `thumbs`.
