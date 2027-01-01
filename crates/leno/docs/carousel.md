# Carousel

Divide slides into pages, follow a drag or a trackpad, and settle on a page.

## Divide slides into pages

A page is what the viewport shows at once.

```rust
use leno::behavior::roving::Nav;
use leno::pattern::carousel::Pages;

let pages = Pages::new(7).view(3);
assert_eq!(pages.count(), 3);
assert_eq!(pages.slides(2).collect::<Vec<_>>(), [4, 5, 6]);
assert_eq!(pages.describe(1), "Slides 4 to 6 of 7");

assert_eq!(pages.to(2, Nav::Next), None);
assert_eq!(pages.looping(true).to(2, Nav::Next), Some(0));
```

The last page is filled up with slides of the page before it. A looping carousel goes on with the first slides instead. Slides that fit in one page need no buttons or dots: `count` is one.

## Turn and draw

`Track` holds the position, counted in slides. Ask `place` where each slide goes, and multiply by the distance from one slide to the next.

```rust
use leno::Ms;
use leno::behavior::roving::{Nav, Orientation};
use leno::pattern::carousel::{Pages, Track};

let pages = Pages::new(4);
let mut page = 0;
let mut track = Track::new(pages, page, Orientation::Horizontal);
let width = pages.slide_length(400.0, 16.0);
track.measure(width + 16.0);
track.settle(0.4);

if let Some(to) = track.turn(Nav::Next, Ms(0)) {
    page = to;
}
track.follow(pages, page, Ms(0));

let mut now = Ms(0);
while track.tick(now) {
    let _x = pages.place(1, track.position(now)) * (width + 16.0);
    now = now.after(Ms(16));
}
assert_eq!(pages.place(1, track.position(now)), 0.0);
```

The app owns the page. When it keeps the old one, `follow` moves the slides back.

## Drag and flick

Send pointer and trackpad input as for a [swipe](crate::behavior::swipe). A slow drag settles on the nearest page, and a flick turns one page.

```rust
use leno::Ms;
use leno::behavior::roving::Orientation;
use leno::behavior::swipe::Input;
use leno::pattern::carousel::{Pages, Track};

let mut track = Track::new(Pages::new(4), 0, Orientation::Horizontal);
track.measure(400.0);
track.drag(Input::Down { now: Ms(0) }, Ms(0));
track.drag(Input::Move { dx: -80.0, dy: 2.0, now: Ms(60) }, Ms(60));
assert!(track.taking());
assert_eq!(track.drag(Input::Up { now: Ms(60) }, Ms(60)), Some(1));
```

| API | Meaning |
| --- | --- |
| `turn`, `drag` | Propose a page and move towards it. Quick turns add up. |
| `follow` | Take the page the app has now. |
| `tick` | Whether to draw another frame. |
| `taking` | The drag moves the slides, so it is not a click. |
| `wake_at` | When to send `Input::Wake`, for a trackpad that never reports its end. |
| `settle` | The settle time. Zero jumps, for reduced motion. |

## Turn pages automatically

`Autoplay` starts stopped. Start it unless people asked for less motion, and always show its button.

```rust
use leno::Ms;
use leno::behavior::auto_close::Hold;
use leno::pattern::carousel::Autoplay;

let mut autoplay = Autoplay::new(Ms(5000));
autoplay.play(Ms(0));
autoplay.hold(Hold::Hover, true, Ms(4000));
autoplay.hold(Hold::Hover, false, Ms(9000));
assert!(autoplay.due(Ms(10_000)));
```

Hold it while the pointer is over the carousel. Stop it when keyboard focus moves in and when people turn a page themselves. Announce the slides then, and stay silent while it plays. Slides outside the page must not take focus.
