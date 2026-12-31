## API reference

| Call | Effect |
| --- | --- |
| [`RadioGroup::new`](./api/leno_gpui_ui/radio/struct.RadioGroup.html#method.new) | Give the group a stable ID and accessible name. |
| [`RadioGroup::option`](./api/leno_gpui_ui/radio/struct.RadioGroup.html#method.option) | Supply a unique key and visible label for each option. |
| [`RadioGroup::option_enabled`](./api/leno_gpui_ui/radio/struct.RadioGroup.html#method.option_enabled) | Pass `false` to skip the option during arrow navigation. |
| [`RadioGroup::build`](./api/leno_gpui_ui/radio/struct.RadioGroup.html#method.build) | Pass the selected key and a change listener. An unknown key leaves every option unchecked. |

[GPUI bindings](./api/leno_gpui/choices/index.html)

## Styling

The view density sets the mark diameter and label size.

## Accessibility

The group has one Tab stop. Arrow keys move focus and selection together.
