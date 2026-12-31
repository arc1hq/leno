## API reference

| Call | Effect |
| --- | --- |
| [`Slider::new`](./api/leno_gpui_ui/slider/struct.Slider.html#method.new) | Pass the theme and an accessible name. |
| [`Slider::thumbs`](./api/leno_gpui_ui/slider/struct.Slider.html#method.thumbs) | Name each thumb of a range. |
| [`Slider::value_text`](./api/leno_gpui_ui/slider/struct.Slider.html#method.value_text) | Format the value that assistive technology reads. |
| [`Slider::on_change`](./api/leno_gpui_ui/slider/struct.Slider.html#method.on_change) | Follow every move, including the one that undoes a canceled drag. |
| [`Slider::on_commit`](./api/leno_gpui_ui/slider/struct.Slider.html#method.on_commit) | Run once per finished change. Save here. |
| [`Slider::build`](./api/leno_gpui_ui/slider/struct.Slider.html#method.build) | Pass a `slider::Model` stored in the view. `Model::set_disabled` and `Model::set_orientation` change it later. |

[GPUI bindings](./api/leno_gpui/slider/index.html)

## Styling

The track fills with `well` and the range with `accent`. Give a vertical slider’s parent a height.

## Accessibility

Each thumb is a slider with its own range, so a neighbor limits it. The track and every thumb share one name unless you call `thumbs`.
