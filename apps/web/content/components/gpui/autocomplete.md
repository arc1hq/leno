## API reference

| Call | Effect |
| --- | --- |
| [`Autocomplete::new`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.new) | Takes a key and an accessible name. |
| [`Autocomplete::placeholder`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.placeholder) | Shows a hint while the field is empty. |
| [`Autocomplete::empty`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.empty) | Sets the text shown when nothing matches. |
| [`Autocomplete::build`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.build) | Takes an `Entity<Model>` and the suggestions. Subscribe to the model to receive the text. |

[GPUI bindings](./api/leno_gpui/combobox/index.html)

## Styling

It looks like an [Input](./components/gpui/input) with a list below it. Use `style_box`, `style_list` and `style_option` to restyle the parts.

## Accessibility

Nothing is highlighted until an arrow key is pressed, so Enter keeps what was typed. Use [Combobox](./components/gpui/combobox) when only listed values are valid.
