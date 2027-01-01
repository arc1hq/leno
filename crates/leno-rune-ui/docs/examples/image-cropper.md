Your data keeps the crop, and the model keeps the zoom and the drag. Pass each event to the model, then store the crop that you accept.

```rust
use leno_rune_ui::{
    ImageCropper,
    image_cropper::{Crop, Event, Model, Options},
    theme,
};
use rune::{Cx, El, Env, Key, Pixels, Runtime, Tx, col, el};

struct Photo {
    cropper: Model,
    image: Pixels,
    options: Options,
    crop: Crop,
}

impl Photo {
    fn on(&mut self, event: Event, tx: &mut Tx) {
        // Drop what it returns to refuse the crop.
        if let Some(asked) = self.cropper.on(event, self.crop, tx) {
            self.crop = asked.accept(tx).crop;
        }
    }
}

fn view(photo: &Photo, _: &mut Cx<Photo>) -> El {
    let image = el().pixels(&photo.image);
    let cropper = ImageCropper::new(theme(false), "photo", "Profile picture", image, photo.options)
        .round(true)
        .build(&photo.cropper, photo.crop, Photo::on);
    col().size(480.0, 360.0).child(cropper)
}

let options = Options {
    aspect: Some(1.0),
    min: [16, 16],
    // The size of the image in pixels.
    ..Options::new([120, 80])
};
let photo = Photo {
    cropper: Model::new("photo"),
    image: Pixels::from_rgba(120, 80, vec![200; 120 * 80 * 4]),
    options,
    crop: options.largest(),
};
let mut app = Runtime::new(photo, view, (480.0, 360.0), Env::default());
app.frame(0.0);
app.frame(0.0);
app.key(Key::Tab.into());
app.key(Key::Right.into());
app.frame(0.0);
assert_eq!(app.state.crop, Crop::new(21, 0, 80, 80));
```

The crop is in the image's own pixels, whole and inside the image at any zoom. Cut it out with your image library when people save. A round cropper reports the box around the circle.

The cropper fills its parent, so give that a size. Pass the size that the image has after any rotation from its camera. Make a new model for another image.

Set `aspect`, `min`, `max` and `max_zoom` with `Options`. With `draw`, people can drag outside the frame to draw a new one. Without it, that moves the image.

A crop comes back for each step of a zoom and once at the end of a drag. To draw a preview during a drag, read `Model::crop`.
