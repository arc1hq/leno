## API reference

| Call | Effect |
| --- | --- |
| [`Tabs::build`](./api/leno_gpui_ui/tabs/struct.Tabs.html#method.build) | Pass the selected key, a panel builder and a change listener. An unknown key falls back to the first enabled tab. |
| [`Tabs::tab_enabled`](./api/leno_gpui_ui/tabs/struct.Tabs.html#method.tab_enabled) | Pass `false` to let arrow keys focus the tab without selecting it. |
| [`Tabs::activation`](./api/leno_gpui_ui/tabs/struct.Tabs.html#method.activation) | Use `Activation::Manual` to wait for Enter or Space before switching panels. |
| [`Tabs::orientation`](./api/leno_gpui_ui/tabs/struct.Tabs.html#method.orientation) | Use `Orientation::Vertical` to stack tabs beside the panel. |
| [`Tabs::disabled`](./api/leno_gpui_ui/tabs/struct.Tabs.html#method.disabled) | Disable the strip and remove the panel’s Tab stop. Disable interactive children separately. |

[GPUI bindings](./api/leno_gpui/tabs/index.html)

## Styling

Choose `Line` or `Pill`. The indicator follows measured label bounds and settles within 230 ms.

## Accessibility

Use stable tab keys. The active tab and its panel are keyboard reachable.
