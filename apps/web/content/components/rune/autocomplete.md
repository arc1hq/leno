## API reference

| Call | Effect |
| --- | --- |
| [`Autocomplete::new`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.new) | Takes a key and an accessible name. |
| [`placeholder`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.placeholder) | Shows a hint while the field is empty. |
| [`empty`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.empty) | Sets the text shown when nothing matches. |
| [`build`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.build) | Takes an `autocomplete::Model`, the suggestions, a way to reach the model in your state and a handler. Pass each input it receives to `Model::on`, which returns true when the text changed. |

## Styling

It looks like an [Input](./components/rune/input) with a list below it. Use `style_box`, `style_list` and `style_option` to restyle the parts.

## Accessibility

Nothing is highlighted until an arrow key is pressed, so Enter keeps what was typed. Use [Combobox](./components/rune/combobox) when only listed values are valid.
