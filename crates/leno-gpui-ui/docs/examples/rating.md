The app keeps the score. The handler receives the score that a person picked, or `None` once they removed it.

```rust
use gpui::{Context, Window, prelude::*};
use leno_gpui_ui::{Rating, rating::Scale, theme};

#[derive(Default)]
struct Review {
    score: Option<f32>,
}

impl Render for Review {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let change = cx.listener(|review, score: &Option<f32>, _, cx| {
            review.score = *score;
            cx.notify();
        });
        Rating::new(theme(false), "rating", "Your rating")
            .scale(Scale::new(5).half(true).clearable(true))
            .build(self.score, change, window, cx)
    }
}

fn average() -> impl IntoElement {
    Rating::new(theme(false), "average", "Average rating").display(3.7)
}
```

To name the score below the pointer, such as "Good", give `Rating` an `on_preview` handler. It receives each score that the stars preview, and `None` once they show the saved one again.

`display` only shows a score, and takes any fraction of a star.
