## API reference

| Call | Effect |
| --- | --- |
| [`DatePicker::new`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.new) | Takes the theme, a key, a name and the rules. |
| [`DatePicker::placeholder`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.placeholder) | Shows a text while nothing is picked. |
| [`DatePicker::clear`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.clear) | Shows a button with this name that empties the field. |
| [`DatePicker::presets`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.presets) | Offers dates or ranges beside the calendar. Ones that the rules do not allow are dim. |
| [`DatePicker::calendar`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.calendar) | Sets the options of the calendar inside, such as week numbers. |
| [`DatePicker::ends`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.ends) | Names the start and the end that people type. |
| [`DatePicker::explain`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.explain) | Words the errors for typed dates. |
| [`DatePicker::description`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.description) | Adds help below the field. An `error` takes its place. |
| [`DatePicker::build`](./api/leno_gpui_ui/date_picker/struct.DatePicker.html#method.build) | Takes the `date_picker::Model`, the value and a handler. The handler gets each value that people pick or type. |
| [`Model::typed`](./api/leno_gpui_ui/date_picker/struct.Model.html#method.typed) | Lets people type as well, in the order of a [`Format`](./api/leno/pattern/date_field/struct.Format.html). |
| [`Model::open`](./api/leno_gpui_ui/date_picker/struct.Model.html#method.open) | Opens the calendar. `close` closes it. |

The [calendar](./components/gpui/calendar) lists the rules. A range can be pasted whole, such as "Nov 2 – Nov 5, 2026".

[GPUI bindings](./api/leno_gpui/calendar/index.html)

## Styling

The field looks like an input, and the calendar floats on `surface`. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

The button says the field’s name and its value. Focus moves to the selected day when the calendar opens, and back once it closes. Errors are part of the field’s description.
