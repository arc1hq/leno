## API reference

| Call | Effect |
| --- | --- |
| [`DatePicker::new`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.new) | Takes the theme, a name and the options, which hold the rules. |
| [`placeholder`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.placeholder) | Shows a text while nothing is picked. |
| [`clear`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.clear) | Shows a button with this name that empties the field. |
| [`presets`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.presets) | Offers dates or ranges beside the calendar. Ones that the rules do not allow are dim. |
| [`calendar`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.calendar) | Sets the options of the calendar inside, such as week numbers. |
| [`ends`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.ends) | Names the start and the end that people type. |
| [`explain`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.explain) | Words the errors for typed dates. |
| [`description`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.description) | Adds help below the field. An `error` takes its place. |
| [`build`](./api/leno_rune_ui/date_picker/struct.DatePicker.html#method.build) | Takes the `date_picker::Model`, where it is kept and a handler. Pass each event to `Model::on` with the same options. |
| [`Model::typed`](./api/leno_rune_ui/date_picker/struct.Model.html#method.typed) | Lets people type as well, in the order of a [`Format`](./api/leno/pattern/date_field/struct.Format.html). |
| [`Model::open`](./api/leno_rune_ui/date_picker/struct.Model.html#method.open) | Opens the calendar. `close` closes it. |

The [calendar](./components/rune/calendar) lists the rules. A range can be pasted whole, such as "Nov 2 – Nov 5, 2026".

## Styling

The field looks like an input, and the calendar floats on `surface`. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

The button says the field’s name and its value. Focus moves to the selected day when the calendar opens, and back once it closes. Errors are part of the field’s description.
