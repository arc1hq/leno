## API reference

| Call | Effect |
| --- | --- |
| [`Model::new`](./api/leno_gpui_ui/select/struct.Model.html#method.new) | Store one model per field across renders. |
| [`Select::build`](./api/leno_gpui_ui/select/struct.Select.html#method.build) | Pass items, an optional selected key and a listener. Commit the key from the listener. |
| [`Item::enabled`](./api/leno_gpui_ui/select/struct.Item.html#method.enabled) | Pass `false` to prevent selection. The field disables itself when no items are enabled. |
| [`Model::highlight`](./api/leno_gpui_ui/select/struct.Model.html#method.highlight) | Read the highlighted row index separately from the saved key. |
| [`Select::width`](./api/leno_gpui_ui/select/struct.Select.html#method.width) | Set the trigger and list width in logical pixels. The minimum is 64. |

[GPUI bindings](./api/leno_gpui/select/index.html)

## Styling

Use `placeholder` when no item matches the selected key.

## Accessibility

The trigger keeps focus while the [select model](./api/leno/pattern/select/index.html) tracks navigation.
