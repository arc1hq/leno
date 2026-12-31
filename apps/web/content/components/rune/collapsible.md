## API reference

| Call | Effect |
| --- | --- |
| [`Collapsible::new`](./api/leno_rune_ui/collapsible/struct.Collapsible.html#method.new) | Takes the theme, a title and whether it is open. |
| [`disabled`](./api/leno_rune_ui/collapsible/struct.Collapsible.html#method.disabled) | Keeps the section as it is. |
| [`build`](./api/leno_rune_ui/collapsible/struct.Collapsible.html#method.build) | Takes the content and a handler that receives the proposed state. |

## Styling

The panel slides and the chevron turns, or both jump with motion off. Use `style_trigger` and `style_panel` to restyle the parts.

## Accessibility

The title is a button that reports whether the section is open. Closed content leaves the Tab order at once. Use [Accordion](./components/rune/accordion) for a list of sections.
