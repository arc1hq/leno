## API reference

| Call | Effect |
| --- | --- |
| [`Controls::checkbox`](./api/leno_gpui_ui/controls/struct.Controls.html#method.checkbox) | Pass a boolean or `Checked`. The listener receives a proposed `&bool`. |
| [`CheckboxGroup::parent`](./api/leno_gpui_ui/checkbox/struct.CheckboxGroup.html#method.parent) | Derive the parent value from the current selection and child keys. |
| [`CheckboxGroup::press`](./api/leno_gpui_ui/checkbox/struct.CheckboxGroup.html#method.press) | Toggle a child and remember its selection for the next parent cycle. |
| [`CheckboxGroup::press_parent`](./api/leno_gpui_ui/checkbox/struct.CheckboxGroup.html#method.press_parent) | Cycle through all, none and the previous partial selection. Pass disabled keys separately. |

[GPUI bindings](./api/leno_gpui/choices/index.html)

## Styling

The mark and label share one hit area. Hover changes the mark alone.

## Accessibility

The checkbox exposes On, Off or Mixed. Activating a mixed checkbox proposes `true`.
