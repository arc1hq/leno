## API reference

[`Tabs::new(key, name)`](./api/leno_rune_ui/tabs/struct.Tabs.html#method.new) creates a horizontal strip by default.

| Call | Effect |
| --- | --- |
| [`orientation`](./api/leno_rune_ui/tabs/struct.Tabs.html#method.orientation) | `Orientation::Vertical` stacks the tabs beside the panel. |
| [`activation`](./api/leno_rune_ui/tabs/struct.Tabs.html#method.activation) | `Activation::Manual` moves focus without switching panels until Enter or Space. |
| [`tab`](./api/leno_rune_ui/tabs/struct.Tabs.html#method.tab) | Adds a tab with a unique key in navigation order. |
| [`tab_enabled`](./api/leno_rune_ui/tabs/struct.Tabs.html#method.tab_enabled) | Keeps unavailable tabs focusable without selecting them. |
| [`disabled`](./api/leno_rune_ui/tabs/struct.Tabs.html#method.disabled) | Blocks the strip and panel together. |
| [`build`](./api/leno_rune_ui/tabs/struct.Tabs.html#method.build) | Takes the theme, selected key, panel builder and change handler. Only the active panel mounts. |

A missing or disabled key falls back to the first enabled tab. With none enabled, no panel mounts.

## Styling

[`TabVariant::Line`](./api/leno_rune_ui/tabs/enum.TabVariant.html#variant.Line) draws the indicator along the edge facing the panel. `Pill` highlights the selected tab. Indicator motion never delays panel updates.

## Accessibility

The selected tab labels its [panel](./api/leno_rune/tabs/fn.panel.html). Reserve `{key}-panel` for this association.
