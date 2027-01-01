## API reference

| Call | Effect |
| --- | --- |
| [`Stepper::new`](./api/leno_gpui_ui/stepper/struct.Stepper.html#method.new) | Takes the theme, a key, an accessible name and the steps. |
| [`Stepper::vertical`](./api/leno_gpui_ui/stepper/struct.Stepper.html#method.vertical) | Stacks the steps. |
| [`Stepper::linear`](./api/leno_gpui_ui/stepper/struct.Stepper.html#method.linear) | Pass `false` to let people open the steps in any order. |
| [`Stepper::state_text`](./api/leno_gpui_ui/stepper/struct.Stepper.html#method.state_text) | Says each state in your own words. |
| [`Stepper::rtl`](./api/leno_gpui_ui/stepper/struct.Stepper.html#method.rtl) | Starts at the right. |
| [`Stepper::build`](./api/leno_gpui_ui/stepper/struct.Stepper.html#method.build) | Takes the key of the current step and a handler that receives the key of the step to open. |

Each `Step` has a key and a title. `description` adds a line below it, `disabled` blocks the step, and `mark` takes `Mark::Failed` for a step that needs attention or `Mark::Done` for one that was finished early.

[GPUI bindings](./api/leno_gpui/stepper/index.html)

## Styling

Change the sizes in `metrics.stepper`. The current step uses `accent`, and a failed one uses `error`.

## Accessibility

Steps are a list of buttons in one Tab stop, and the current one is marked. Each says its state, such as “Done” or “Not available yet”. Use `state_text` to say it in another language.
