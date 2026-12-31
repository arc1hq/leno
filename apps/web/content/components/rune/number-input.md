## API reference

| Call | Effect |
| --- | --- |
| [`NumberInput::new`](./api/leno_rune_ui/number_input/struct.NumberInput.html#method.new) | Takes a key and an accessible name. |
| [`number`](./api/leno_rune_ui/number_input/struct.NumberInput.html#method.number) | Sets the limits, step and format with a [`Number`](./api/leno/pattern/number/struct.Number.html). |
| [`description`](./api/leno_rune_ui/number_input/struct.NumberInput.html#method.description) | Adds help below the field. |
| [`error`](./api/leno_rune_ui/number_input/struct.NumberInput.html#method.error) | Marks the field invalid and replaces the description. |
| [`build`](./api/leno_rune_ui/number_input/struct.NumberInput.html#method.build) | Takes a `number_input::Model` and a handler that receives each settled value. |

Leaving the field or pressing Enter checks the text. A number outside the limits moves to the nearest one, and text that is not a number restores the last value.

## Styling

The number is centered between its step buttons. Use `style_box`, `style_label` and `style_message` to restyle the parts.

## Accessibility

The field is a spin button that reports its value and limits. The step buttons repeat while held and stay out of the Tab order, because the arrow keys do the same.
