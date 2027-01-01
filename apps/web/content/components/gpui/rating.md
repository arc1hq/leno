## API reference

| Call | Effect |
| --- | --- |
| [`Rating::new`](./api/leno_gpui_ui/rating/struct.Rating.html#method.new) | Takes the theme, a key and an accessible name. |
| [`Rating::scale`](./api/leno_gpui_ui/rating/struct.Rating.html#method.scale) | Takes a `rating::Scale`: the number of stars, which is 5 by default, and whether it offers half stars and removing the score. |
| [`Rating::build`](./api/leno_gpui_ui/rating/struct.Rating.html#method.build) | Takes the score and a handler that receives a changed one, or `None` once it is removed. |
| [`Rating::display`](./api/leno_gpui_ui/rating/struct.Rating.html#method.display) | Only shows a score, in any fraction of a star. |
| [`Rating::value_text`](./api/leno_gpui_ui/rating/struct.Rating.html#method.value_text) | Says each score in your own words. |
| [`Rating::style_star`](./api/leno_gpui_ui/rating/struct.Rating.html#method.style_star) | Restyles the filled part of every star. |
| [`Rating::rtl`](./api/leno_gpui_ui/rating/struct.Rating.html#method.rtl) | Puts the first star at the right. |
| [`Rating::disabled`](./api/leno_gpui_ui/rating/struct.Rating.html#method.disabled) | Blocks the rating and dims it. |
| [`Rating::density`](./api/leno_gpui_ui/rating/struct.Rating.html#method.density) | Sets the density for this rating. |

[`Scale::half`](./api/leno/pattern/rating/struct.Scale.html#method.half) offers half stars, and [`Scale::clearable`](./api/leno/pattern/rating/struct.Scale.html#method.clearable) lets people remove their score.

[GPUI bindings](./api/leno_gpui/rating/index.html)

## Styling

Stars use the size in `sizes().stars`, which follows the density, and the `accent` color. Use `style_star` to restyle their filled part, such as with another color.

## Accessibility

The stars are one slider that says its score, such as “3.5 of 5 stars”. A rating that only shows a score is read out, but takes no focus.
