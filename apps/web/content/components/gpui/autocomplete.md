## API reference

| Call | Effect |
| --- | --- |
| [`Autocomplete::new`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.new) | Takes a key and an accessible name. |
| [`Autocomplete::placeholder`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.placeholder) | Shows a hint while the field is empty. |
| [`Autocomplete::empty`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.empty) | Sets the text shown when nothing matches. |
| [`Autocomplete::loading`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.loading) | Sets the text for when suggestions take a while to load. |
| [`Autocomplete::failed`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.failed) | Sets the text for when they could not load, and the words of the row that tries again. |
| [`Autocomplete::results`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.results) | Says to a screen reader how many suggestions there are. |
| [`Autocomplete::build`](./api/leno_gpui_ui/autocomplete/struct.Autocomplete.html#method.build) | Takes an `Entity<Model>` and the suggestions. Subscribe to the model to receive the text. |

To load suggestions while people type, give the list a function that asks your server. Keep an [`AsyncOptions`](./api/leno_gpui/async_options/struct.AsyncOptions.html) in an entity and pass it to `Model::set_source`. It waits for a pause in the typing, drops answers that come too late, and asks for the next page near the end of the list. [Combobox](./components/gpui/combobox#options-from-a-server) shows how, with code.

[GPUI bindings](./api/leno_gpui/combobox/index.html)

## Styling

It looks like an [Input](./components/gpui/input) with a list below it. Use `style_box`, `style_list` and `style_option` to restyle the parts.

## Accessibility

Nothing is highlighted until an arrow key is pressed, so Enter keeps what was typed. Use [Combobox](./components/gpui/combobox) when only listed values are valid.
