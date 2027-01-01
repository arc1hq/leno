## API reference

| Call | Effect |
| --- | --- |
| [`Autocomplete::new`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.new) | Takes a key and an accessible name. |
| [`placeholder`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.placeholder) | Shows a hint while the field is empty. |
| [`empty`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.empty) | Sets the text shown when nothing matches. |
| [`loading`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.loading) | Sets the text for when suggestions take a while to load. |
| [`failed`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.failed) | Sets the text for when they could not load, and the words of the row that tries again. |
| [`results`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.results) | Says to a screen reader how many suggestions there are. |
| [`build`](./api/leno_rune_ui/autocomplete/struct.Autocomplete.html#method.build) | Takes an `autocomplete::Model`, the suggestions, a way to reach the model in your state and a handler. Pass each input it receives to `Model::on`, which returns true when the text changed. |

To load suggestions while people type, give the list a function that asks your server. Keep an [`AsyncOptions`](./api/leno_rune/async_options/struct.AsyncOptions.html) in your state and pass it to `Model::poll` from the app’s poll hook. It waits for a pause in the typing, drops answers that come too late, and asks for the next page near the end of the list. [Combobox](./components/rune/combobox#options-from-a-server) shows how, with code.

## Styling

It looks like an [Input](./components/rune/input) with a list below it. Use `style_box`, `style_list` and `style_option` to restyle the parts.

## Accessibility

Nothing is highlighted until an arrow key is pressed, so Enter keeps what was typed. Use [Combobox](./components/rune/combobox) when only listed values are valid.
