## API reference

| Call | Effect |
| --- | --- |
| [`TimeInput::new`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.new) | Takes a key and a name. |
| [`TimeInput::min`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.min) | Sets the earliest time allowed. |
| [`TimeInput::max`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.max) | Sets the latest time allowed. |
| [`TimeInput::clear`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.clear) | Shows a button that empties the field. It takes a key and a name. |
| [`TimeInput::explain`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.explain) | Words the errors for values that are unfinished or past a limit. |
| [`TimeInput::names`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.names) | Takes the words of another language. |
| [`TimeInput::read_only`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.read_only) | Lets people copy the value, but not change it. |
| [`TimeInput::ends`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.ends) | Names the start and the end of a range. |
| [`TimeInput::build`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.build) | Takes the theme and an `Entity<Model>`. Subscribe to its `Event`. |
| [`TimeInput::build_range`](./api/leno_gpui_ui/time_input/struct.TimeInput.html#method.build_range) | Draws a start and an end in one box. It takes two models. |

The model holds the value and a [`Format`](./api/leno/pattern/date_field/struct.Format.html): `Format::time` for AM and PM, or `Format::time_24`. Add seconds with `with_seconds`. After `Event::Change`, read the new value from the model.

[GPUI bindings](./api/leno_gpui/date_field/index.html)

## Styling

The field looks like an input, with digits of equal width. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

Every part is a spin button with its own name, value and limits. AM and PM are a part too. A start and an end are two groups, named by `ends`.
