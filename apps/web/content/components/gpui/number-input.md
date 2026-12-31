## API reference

| Call | Effect |
| --- | --- |
| [`NumberInput::new`](./api/leno_gpui_ui/number_input/struct.NumberInput.html#method.new) | Takes a key and an accessible name. |
| [`NumberInput::number`](./api/leno_gpui_ui/number_input/struct.NumberInput.html#method.number) | Sets the limits, step and format with a [`Number`](./api/leno/pattern/number/struct.Number.html). |
| [`NumberInput::description`](./api/leno_gpui_ui/number_input/struct.NumberInput.html#method.description) | Adds help below the field. |
| [`NumberInput::error`](./api/leno_gpui_ui/number_input/struct.NumberInput.html#method.error) | Marks the field invalid and replaces the description. |
| [`NumberInput::build`](./api/leno_gpui_ui/number_input/struct.NumberInput.html#method.build) | Takes an `Entity<Model>`. Subscribe to it to receive each settled value. |

[GPUI bindings](./api/leno_gpui/number_input/index.html)

## Styling

The number is centered between its step buttons. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

The field is a spin button that reports its value and limits. The step buttons repeat while held and stay out of the Tab order, because the arrow keys do the same.
