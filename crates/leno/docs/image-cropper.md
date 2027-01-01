# Image cropper

Choose a part of an image with a frame that moves, resizes and stays put while the image zooms under it. The crop is a rectangle in the image's own pixels, in whole numbers, so it does not depend on the zoom, the window or the scale of the display. Cutting and encoding the pixels is up to the host.

## Start with a crop

Describe the image and what a crop of it may be. The host keeps the crop and passes it with every call.

```rust
use leno::pattern::image_cropper::{Crop, Options};

let options = Options {
    aspect: Some(1.),
    min: [200, 200],
    ..Options::new([4000, 3000])
};
let crop = options.largest();
assert_eq!(crop, Crop::new(500, 0, 3000, 3000));
```

When the ratio or a limit changes, keep what you can of the crop:

```rust
use leno::pattern::image_cropper::{Crop, Options};

let wide = Options { aspect: Some(2.), ..Options::new([800, 600]) };
let crop = wide.fit(Crop::new(300, 100, 200, 400));
assert_eq!(crop, Crop::new(200, 200, 400, 200));
assert_eq!(wide.fit(crop), crop);
```

## Drag the frame

Measure the surface in the same coordinates as the pointer. Everything that `on` returns is a proposal: change your crop to accept it, or do nothing to refuse. Speak [`Reply::say`] once you accepted.

```rust
use leno::pattern::image_cropper::{Button, Crop, Cropper, Input, Options};

let mut crop = Crop::new(0, 0, 400, 400);
let mut cropper = Cropper::new(Options { padding: 0., ..Options::new([2000, 1000]) });
cropper.on(Input::Surface([0., 0., 400., 200.]), crop);
// One point on screen is five pixels of the image.
assert_eq!(cropper.frame(crop), Some([0., 0., 80., 80.]));

cropper.on(Input::Down { at: [40., 40.], button: Button::Primary }, crop);
cropper.on(Input::Move { at: [60., 50.], even: false }, crop);
assert_eq!(cropper.crop(crop), Crop::new(100, 50, 400, 400));

let reply = cropper.on(Input::Up, crop);
if let Some(change) = reply.change {
    crop = change.crop;
}
assert_eq!(crop, Crop::new(100, 50, 400, 400));
assert_eq!(reply.say.as_deref(), Some("Crop 400 by 400 at 100, 50."));
```

| Press on | Result |
| --- | --- |
| Inside the frame | Move the frame |
| An edge or corner | Resize it. Hold Shift to keep its shape |
| Beside it, with `draw` | Draw a new frame. Hold Shift for a square |
| Beside it, without `draw` | Move the image under the frame |
| Anything, with Space or the middle button | Move the image under the frame |

## Zoom under the frame

The frame keeps its place and size on screen, so it sees less of a closer image. At the smallest or largest crop it follows the image instead. Zooming back gives the same crop, whatever was rounded on the way.

```rust
use leno::pattern::image_cropper::{Crop, Cropper, Input, Options, Zoom};

let crop = Crop::new(500, 250, 1000, 500);
let mut cropper = Cropper::new(Options { padding: 0., ..Options::new([2000, 1000]) });
cropper.on(Input::Surface([0., 0., 400., 200.]), crop);

let reply = cropper.on(Input::Zoom(Zoom::To(2.)), crop);
let closer = reply.change.map_or(crop, |change| change.crop);
assert_eq!(closer, Crop::new(750, 375, 500, 250));
assert_eq!(cropper.frame(closer), Some([100., 50., 200., 100.]));
```

A crop that the host sets comes into view by itself. So does a frame that was dragged out of it.

## Keyboard

The surface is one Tab stop. `takes` tells whether a key is for the cropper.

| Key | Action |
| --- | --- |
| Arrows | Move the frame |
| Alt and arrows | Resize it from the bottom right corner |
| Shift | Go ten times as far |
| +, - | Zoom in, zoom out |
| 0 | Show the whole image |
| Home | Reset the crop and the zoom |
| Escape | Put a drag back |

A step is one pixel of the image, or one point on screen where that is more. Zoom in to place the frame more exactly.

## Draw it

| Read | Use |
| --- | --- |
| `image` | Where to draw the image, relative to the surface |
| `frame` | Where to draw the frame |
| `crop` | The crop to show, which a drag may be changing |
| `is_dragging` | When to show lines at the thirds |
| `zoom`, `max_zoom` | The value and the end of a zoom slider |
| `cursor` | The pointer |
