Your data keeps the crop, and the model keeps the zoom and the drag. Store each crop and return `true`, or return `false` to refuse it.

```rust
use gpui::{App, Context, Window, div, prelude::*, px};
use leno_gpui_ui::{
    ImageCropper,
    image_cropper::{Crop, Model, Options},
    theme,
};

struct Photo {
    cropper: Model,
    options: Options,
    crop: Crop,
}

impl Photo {
    fn new(cx: &App) -> Self {
        let options = Options {
            aspect: Some(1.),
            min: [128, 128],
            // The size of the image in pixels.
            ..Options::new([1200, 800])
        };
        Self {
            cropper: Model::new("photo", cx),
            options,
            crop: options.largest(),
        }
    }
}

impl Render for Photo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let cropper = ImageCropper::new(
            theme(false),
            "photo",
            "Profile picture",
            "photos/beach.jpg",
            self.options,
        )
        .round(true)
        .on_change(move |change, _, cx| {
            view.update(cx, |this, cx| {
                this.crop = change.crop;
                cx.notify();
                true
            })
        })
        .build(&self.cropper, self.crop, window, cx);

        div().w(px(480.)).h(px(360.)).child(cropper)
    }
}
```

The crop is in the image's own pixels, whole and inside the image at any zoom. Cut it out with your image library when people save. A round cropper reports the box around the circle.

The cropper fills its parent, so give that a size. Pass the size that the image has after any rotation from its camera. Make a new model for another image.

Set `aspect`, `min`, `max` and `max_zoom` with `Options`. With `draw`, people can drag outside the frame to draw a new one. Without it, that moves the image.

`on_change` runs for each step of a zoom and once at the end of a drag. To draw a preview during a drag, read `Model::crop`.
