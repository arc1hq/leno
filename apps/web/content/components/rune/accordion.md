## API reference

| Call | Effect |
| --- | --- |
| [`Accordion::new`](./api/leno_rune_ui/accordion/struct.Accordion.html#method.new) | Takes the theme. |
| [`item`](./api/leno_rune_ui/accordion/struct.Accordion.html#method.item) | Adds a section with a unique key, a title and its content. |
| [`item_enabled`](./api/leno_rune_ui/accordion/struct.Accordion.html#method.item_enabled) | Pass `false` to keep a section from changing. |
| [`level`](./api/leno_rune_ui/accordion/struct.Accordion.html#method.level) | Sets the heading level of the titles. The default is 3. |
| [`build`](./api/leno_rune_ui/accordion/struct.Accordion.html#method.build) | Takes an `accordion::Model` and a handler that receives the pressed key. |

The handler accepts a press with `model.on(&key, Input::Toggle)`. `Model::single` closes the open section when another opens.

## Styling

A `border` line divides the sections. Use `style_trigger` and `style_panel` to restyle the parts.

## Accessibility

Each title is a button inside a heading and reports whether its section is open. Closed content leaves the Tab order at once.
