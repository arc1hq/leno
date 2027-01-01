# Rating

Pick a score in whole or half stars, with a preview under the pointer.

## Keep the score in the application

`Rating` only knows what the pointer previews. Each input takes the saved score and may return a score to save. `None` is no score.

```rust
use leno::pattern::rating::{Input, Key, Rating, Row, Scale};

let mut rating = Rating::new(Scale::new(5).half(true));
let row = Row { bounds: [0.0, 0.0, 100.0, 20.0], rtl: false };
let mut score = Some(2.0);

rating.on(Input::Hover { at: [65.0, 10.0], row }, score);
assert_eq!(rating.shown(score), 3.5);
rating.on(Input::Leave, score);
assert_eq!(rating.shown(score), 2.0);

if let Some(change) = rating.on(Input::Key(Key::More), score) {
    score = change.score;
}
assert_eq!(score, Some(2.5));
```

Draw `shown`, and let `fill` say how much of each star to cover. A saved score can be any fraction, such as an average of 3.7, even when people can only pick whole stars.

## Measure the row

Stars share the width of `Row` evenly, so the whole row is one target without gaps. Measure it when the pointer goes down and reuse it until the pointer goes up. Dragging moves the preview, releasing outside every star changes nothing, and `Cancel` drops the preview.

## Clear a score

With `Scale::clearable`, pressing the saved score again removes it. So do `Clear`, Home, and stepping below the first score. Without it, the lowest score people can pick is one step.

## Say the score

Expose the row as one slider from 0 to the number of stars. `value_text` gives its value in English. Use your own words for other languages.

```rust
use leno::pattern::rating::value_text;

assert_eq!(value_text(Some(3.0), 5), "3 of 5 stars");
assert_eq!(value_text(None, 5), "No rating");
```

| Input | Result |
| --- | --- |
| `Hover`, `Leave` | Preview a score, or stop |
| `Down`, `Move`, `Up` | Drag the preview and pick what is under the pointer |
| `Cancel` | Drop the preview and keep the saved score |
| `Key` | Move by one step, one whole star or to an end |
| `Set` | Pick the nearest score, for assistive technology |
| `Clear` | Remove the score, if that is allowed |
