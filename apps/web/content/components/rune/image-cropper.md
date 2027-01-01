## API reference

| Call | Effect |
| --- | --- |
| [`ImageCropper::new`](./api/leno_rune_ui/image_cropper/struct.ImageCropper.html#method.new) | Takes the theme, a key, an accessible name, an element that draws the image, and options. |
| [`Options::new`](./api/leno/pattern/image_cropper/struct.Options.html#method.new) | Takes the size of the image in pixels. Set `aspect`, `min`, `max` and `max_zoom` on it. With `draw`, a drag outside the frame draws a new one. |
| [`Options::largest`](./api/leno/pattern/image_cropper/struct.Options.html#method.largest) | Returns the largest crop that fits, to start with. |
| [`ImageCropper::round`](./api/leno_rune_ui/image_cropper/struct.ImageCropper.html#method.round) | Shows what a round picture would keep. The crop is still the box around it. |
| [`ImageCropper::controls`](./api/leno_rune_ui/image_cropper/struct.ImageCropper.html#method.controls) | Shows or hides the zoom slider and the reset button. |
| [`ImageCropper::rtl`](./api/leno_rune_ui/image_cropper/struct.ImageCropper.html#method.rtl) | Mirrors the controls for right-to-left text. |
| [`ImageCropper::build`](./api/leno_rune_ui/image_cropper/struct.ImageCropper.html#method.build) | Takes an `image_cropper::Model`, your crop and a handler for events. |
| [`Model::on`](./api/leno_rune_ui/image_cropper/struct.Model.html#method.on) | Takes each event and returns the crop it asks for. Accept and store it, or drop it to refuse. |
| [`Model::crop`](./api/leno_rune_ui/image_cropper/struct.Model.html#method.crop) | Returns the crop as it is during a drag, to draw a preview with. |

The crop is in the image’s own pixels. Cut it out with your image library when people save. For another image, make a new model with a key of its own, and show the cropper once the image is loaded.

## Styling

The cropper fills its parent, so give that a size. Its surface follows the radii of the theme, and the frame and its handles use the `thumb` color.

## Accessibility

The frame moves and changes size from the keyboard. The crop is read out after each change, and the zoom is a slider with its own name.
