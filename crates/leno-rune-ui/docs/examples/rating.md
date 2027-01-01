The app keeps the score, and a `Model` for what the pointer previews. `Model::on` returns a score to save.

```rust
use leno_rune_ui::{Rating, rating::{Input, Model, Scale}, theme};
use rune::{Cx, El, Env, Key, Runtime, Tx, col};

struct Review {
    stars: Model,
    score: Option<f32>,
}

fn rate(review: &mut Review, input: Input, tx: &mut Tx) {
    if let Some(change) = review.stars.on(input, review.score, tx) {
        review.score = change.score;
    }
}

fn view(review: &Review, _: &mut Cx<Review>) -> El {
    let style = theme(false);
    col()
        .child(Rating::new(style, "Your rating").build(&review.stars, review.score, rate))
        .child(Rating::new(style, "Average rating").display("average", 3.7, 5))
}

let stars = Model::new("rating", Scale::new(5).half(true).clearable(true));
let review = Review { stars, score: Some(3.0) };
let mut app = Runtime::new(review, view, (300.0, 80.0), Env::default());
app.frame(0.0);

app.key(Key::Tab.into());
app.frame(0.0);
app.key(Key::Right.into());
app.frame(0.0);
assert_eq!(app.state.score, Some(3.5));
```

To name the score below the pointer, such as "Good", read `review.stars.previewing()` in the view. It is `None` while the stars show the saved score.

`display` only shows a score, and takes any fraction of a star.
