## API reference

| Call | Effect |
| --- | --- |
| [`DateInput::new`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.new) | Takes a key, a name and today’s date. |
| [`min`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.min) | Sets the first date allowed. |
| [`max`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.max) | Sets the last date allowed. |
| [`unavailable`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.unavailable) | Refuses days between the limits. |
| [`clear`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.clear) | Shows a button that empties the field. It takes a key and a name. |
| [`explain`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.explain) | Words the errors for values that are unfinished or past a limit. |
| [`names`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.names) | Takes the words of another language. |
| [`read_only`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.read_only) | Lets people copy the value, but not change it. |
| [`trailing`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.trailing) | Puts a button at the end of the field, such as one that opens a calendar. |
| [`ends`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.ends) | Names the start and the end of a range. |
| [`build`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.build) | Takes the theme, the model, where it is kept and a handler. |
| [`build_range`](./api/leno_rune_ui/date_input/struct.DateInput.html#method.build_range) | Draws a start and an end in one box. It takes two models. |

The model holds the value and a [`Format`](./api/leno/pattern/date_field/struct.Format.html), which says which parts there are and their order. `Event::Change` carries the new value. `Event::Submit` follows Return.

## Styling

Each part keeps the room of its longest text, so the field does not move while people type. A narrow field scrolls to the part with focus. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

Every part is a spin button with its own name, value and limits. A start and an end are two groups, named by `ends`. An error is read as part of the field’s description.
