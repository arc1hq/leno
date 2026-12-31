## API reference

| Call | Effect |
| --- | --- |
| [`Collapsible::new`](./api/leno_gpui_ui/collapsible/struct.Collapsible.html#method.new) | Takes the theme, a title and whether it is open. |
| [`Collapsible::disabled`](./api/leno_gpui_ui/collapsible/struct.Collapsible.html#method.disabled) | Keeps the section as it is. |
| [`Collapsible::build`](./api/leno_gpui_ui/collapsible/struct.Collapsible.html#method.build) | Takes the content and a handler that receives the proposed state. |

[GPUI bindings](./api/leno_gpui/disclosure/index.html)

## Styling

The panel slides and the chevron turns, or both jump with motion off. Use `style_trigger` and `style_panel` to restyle the parts.

## Accessibility

The title is a button that reports whether the section is open. Closed content leaves the Tab order when the slide ends. Use [Accordion](./components/gpui/accordion) for a list of sections.
