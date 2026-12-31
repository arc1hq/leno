## API reference

| Call | Effect |
| --- | --- |
| [`Spinner::new`](./api/leno_gpui_ui/spinner/struct.Spinner.html#method.new) | Takes the theme. |
| [`Spinner::size`](./api/leno_gpui_ui/spinner/struct.Spinner.html#method.size) | Sets the diameter in logical pixels. |
| [`Spinner::color`](./api/leno_gpui_ui/spinner/struct.Spinner.html#method.color) | Replaces the `muted` color. |
| [`Spinner::label`](./api/leno_gpui_ui/spinner/struct.Spinner.html#method.label) | Names the spinner for assistive technology. |
| [`Spinner::build`](./api/leno_gpui_ui/spinner/struct.Spinner.html#method.build) | Returns the spinner. |

## Styling

The default diameter is `metrics.spinner`.

## Accessibility

A labeled spinner is a status with that name. Without a label it is hidden, so leave the label out when text beside it says the same thing.
