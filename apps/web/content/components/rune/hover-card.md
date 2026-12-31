## API reference

| Call | Effect |
| --- | --- |
| [`HoverCard::new`](./api/leno_rune_ui/hover_card/struct.HoverCard.html#method.new) | Takes the theme, the trigger’s key and an accessible name. |
| [`side`](./api/leno_rune_ui/hover_card/struct.HoverCard.html#method.side) | Prefers an edge of the trigger. The card flips when it does not fit. |
| [`style_card`](./api/leno_rune_ui/hover_card/struct.HoverCard.html#method.style_card) | Restyles the card, such as its width. |
| [`build`](./api/leno_rune_ui/hover_card/struct.HoverCard.html#method.build) | Takes the trigger, the content, a `hover_card::Model` and where that is kept. |

One model serves many triggers. Call `Model::poll` from the runtime’s poll hook, because the card opens and closes after a delay.

## Styling

The card uses the popover’s surface. Sizes are in `metrics.hover_card`.

## Accessibility

Touch does not open the card, so keep everything in it available at the link’s destination. The card stays open while the pointer moves onto it.
