## API reference

| Call | Effect |
| --- | --- |
| [`Carousel::new`](./api/leno_rune_ui/carousel/struct.Carousel.html#method.new) | Takes the theme, an accessible name, the pages and the page to show. |
| [`Pages::new`](./api/leno/pattern/carousel/struct.Pages.html#method.new) | Takes the number of slides. |
| [`Pages::view`](./api/leno/pattern/carousel/struct.Pages.html#method.view) | Shows this many slides side by side. |
| [`Pages::looping`](./api/leno/pattern/carousel/struct.Pages.html#method.looping) | Goes on past both ends. |
| [`Carousel::autoplay`](./api/leno_rune_ui/carousel/struct.Carousel.html#method.autoplay) | Turns the page after this long, and adds a button that stops it. |
| [`Carousel::dots`](./api/leno_rune_ui/carousel/struct.Carousel.html#method.dots) | Shows a dot for each page. They show by default. |
| [`Carousel::vertical`](./api/leno_rune_ui/carousel/struct.Carousel.html#method.vertical) | Stacks the slides in a view of this height. |
| [`Carousel::gap`](./api/leno_rune_ui/carousel/struct.Carousel.html#method.gap) | Sets the space between two slides. |
| [`Carousel::rtl`](./api/leno_rune_ui/carousel/struct.Carousel.html#method.rtl) | Runs the slides from right to left. |
| [`Carousel::build`](./api/leno_rune_ui/carousel/struct.Carousel.html#method.build) | Takes a `carousel::Model`, the context, a function that draws a slide and a handler for the next page. |
| [`Model::poll`](./api/leno_rune/carousel/struct.Carousel.html#method.poll) | Moves the slides and turns the page for autoplay. Call it from the app’s poll hook, and store the page it returns. |

Your app keeps the page. Store the one that the handler gets. Autoplay waits under the pointer and while the window is in the background. It stops when someone turns a page or moves in with the keyboard, and with reduced motion it starts only from its button.

## Styling

It fills its container’s width, and the tallest slide sets the height. Change the gap, the dots and how fast a page settles in `metrics.carousel`. Use `style_view` to restyle the view around the slides.

## Accessibility

Each slide says its place among the others. Slides out of view take no focus. The button for autoplay says whether it pauses or plays.
