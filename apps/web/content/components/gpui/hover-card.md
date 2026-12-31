## API reference

| Call | Effect |
| --- | --- |
| [`HoverCard::new`](./api/leno_gpui_ui/hover_card/struct.HoverCard.html#method.new) | Takes the theme, the trigger’s key and an accessible name. |
| [`HoverCard::side`](./api/leno_gpui_ui/hover_card/struct.HoverCard.html#method.side) | Prefers an edge of the trigger. The card flips when it does not fit. |
| [`HoverCard::disabled`](./api/leno_gpui_ui/hover_card/struct.HoverCard.html#method.disabled) | Keeps the card closed. |
| [`HoverCard::style_card`](./api/leno_gpui_ui/hover_card/struct.HoverCard.html#method.style_card) | Restyles the card, such as its width. |
| [`HoverCard::build`](./api/leno_gpui_ui/hover_card/struct.HoverCard.html#method.build) | Takes the trigger, the content and a `hover_card::Model`. One model serves many triggers. |

[GPUI bindings](./api/leno_gpui/hover_card/index.html)

## Styling

The card uses the popover’s surface. Sizes are in `metrics.hover_card`.

## Accessibility

Touch does not open the card, so keep everything in it available at the link’s destination. The card stays open while the pointer moves onto it.
