## API reference

| Call | Effect |
| --- | --- |
| [`DateInput::new`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.new) | Takes a key, a name and today’s date. |
| [`DateInput::min`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.min) | Sets the first date allowed. |
| [`DateInput::max`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.max) | Sets the last date allowed. |
| [`DateInput::unavailable`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.unavailable) | Refuses days between the limits. |
| [`DateInput::clear`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.clear) | Shows a button that empties the field. It takes a key and a name. |
| [`DateInput::explain`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.explain) | Words the errors for values that are unfinished or past a limit. |
| [`DateInput::names`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.names) | Takes the words of another language. |
| [`DateInput::read_only`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.read_only) | Lets people copy the value, but not change it. |
| [`DateInput::trailing`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.trailing) | Puts a button at the end of the field, such as one that opens a calendar. |
| [`DateInput::ends`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.ends) | Names the start and the end of a range. |
| [`DateInput::build`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.build) | Takes the theme and an `Entity<Model>`. Subscribe to its `Event`. |
| [`DateInput::build_range`](./api/leno_gpui_ui/date_input/struct.DateInput.html#method.build_range) | Draws a start and an end in one box. It takes two models. |

The model holds the value and a [`Format`](./api/leno/pattern/date_field/struct.Format.html), which says which parts there are and their order. After `Event::Change`, read the new value from the model. `Event::Submit` follows Return.

[GPUI bindings](./api/leno_gpui/date_field/index.html)

## Styling

Each part keeps the room of its longest text, so the field does not move while people type. A narrow field scrolls to the part with focus. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

Every part is a spin button with its own name, value and limits. A start and an end are two groups, named by `ends`. An error is read as part of the field’s description.
