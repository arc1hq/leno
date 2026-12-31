## API reference

| Call | Effect |
| --- | --- |
| [`Skeleton::text`](./api/leno_gpui_ui/skeleton/struct.Skeleton.html#method.text) | Takes the number of text lines. The last of several is shorter. |
| [`Skeleton::block`](./api/leno_gpui_ui/skeleton/struct.Skeleton.html#method.block) | Takes a height and fills the width. |
| [`Skeleton::circle`](./api/leno_gpui_ui/skeleton/struct.Skeleton.html#method.circle) | Takes a diameter. |
| [`Skeleton::build`](./api/leno_gpui_ui/skeleton/struct.Skeleton.html#method.build) | Returns the placeholder. |

## Styling

Placeholders fill with `soft`, and a `sheen` band crosses them in step. With motion off they pulse in place. Line height, gap and timing are in `metrics.skeleton`.

## Accessibility

Placeholders are hidden from assistive technology. Announce loading once for the whole region, for example with a labeled [Spinner](./components/gpui/spinner).
