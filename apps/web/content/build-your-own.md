# Build your own

The logic under the components, without any UI. It is for controls that Leno does not have yet.

## Check whether you need this

- **You want a finished control.** Use a component for [Rune](./components/rune) or [GPUI](./components/gpui). `leno add` copies it into your app, and you can change how it looks there.
- **You want a control that no component covers.** Use the logic on these pages. You draw the control yourself, and the logic decides what a press, a key or a drag does.
- **You use another renderer.** Start with the [host contract](#host). The logic needs no renderer.

New here? Write [your first behavior](#first-behavior), then [combine a few](#compose).

## Read the examples

Where a component uses the logic, its page shows that component. The other pages have buttons that stand in for a pointer, a key or a clock. Press one to see what the logic answers.
