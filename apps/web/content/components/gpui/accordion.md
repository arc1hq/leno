## API reference

| Call | Effect |
| --- | --- |
| [`Accordion::new`](./api/leno_gpui_ui/accordion/struct.Accordion.html#method.new) | Takes the theme. |
| [`Accordion::item`](./api/leno_gpui_ui/accordion/struct.Accordion.html#method.item) | Adds a section with a unique key, a title and its content. |
| [`Accordion::item_enabled`](./api/leno_gpui_ui/accordion/struct.Accordion.html#method.item_enabled) | Pass `false` to keep a section from changing. |
| [`Accordion::level`](./api/leno_gpui_ui/accordion/struct.Accordion.html#method.level) | Sets the heading level of the titles. The default is 3. |
| [`Accordion::build`](./api/leno_gpui_ui/accordion/struct.Accordion.html#method.build) | Takes an `accordion::Model` and a handler that receives the pressed key. |

[GPUI bindings](./api/leno_gpui/disclosure/index.html)

## Styling

A `border` line divides the sections. Use `style_trigger` and `style_panel` to restyle the parts.

## Accessibility

Each title is a button inside a heading and reports whether its section is open. Closed content leaves the Tab order when the slide ends.
