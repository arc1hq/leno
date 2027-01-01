## API reference

| Call | Effect |
| --- | --- |
| [`Rating::new`](./api/leno_rune_ui/rating/struct.Rating.html#method.new) | Takes the theme and an accessible name. |
| [`Rating::build`](./api/leno_rune_ui/rating/struct.Rating.html#method.build) | Takes a `rating::Model`, the score and a handler for its inputs. Pass each input to `Model::on`, which returns a changed score to save. |
| [`Rating::display`](./api/leno_rune_ui/rating/struct.Rating.html#method.display) | Only shows a score out of a number of stars, in any fraction of a star. |
| [`Rating::value_text`](./api/leno_rune_ui/rating/struct.Rating.html#method.value_text) | Says each score in your own words. |
| [`Rating::style_star`](./api/leno_rune_ui/rating/struct.Rating.html#method.style_star) | Restyles the filled part of every star. |
| [`Rating::density`](./api/leno_rune_ui/rating/struct.Rating.html#method.density) | Sets the density for this rating. |

`rating::Model::new` takes a key and a `Scale`, which sets the number of stars. [`half`](./api/leno/pattern/rating/struct.Scale.html#method.half) offers half stars, and [`clearable`](./api/leno/pattern/rating/struct.Scale.html#method.clearable) lets people remove their score. Set the model's `disabled` to block it, and `rtl` to start at the right.

## Styling

Stars use the size in `sizes().stars`, which follows the density, and the `accent` color. Use `style_star` to restyle their filled part, such as with another color.

## Accessibility

The stars are one slider that says its score, such as “3.5 of 5 stars”. A rating that only shows a score is read out, but takes no focus.
