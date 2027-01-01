use super::{Change, Input, Key, Rating, Row, Scale, fill, value_text};

const ROW: Row = Row {
    bounds: [10.0, 0.0, 100.0, 20.0],
    rtl: false,
};

fn at(x: f32) -> [f32; 2] {
    [x, 10.0]
}

fn press(rating: &mut Rating, x: f32, value: Option<f32>) -> Option<Change> {
    rating.on(
        Input::Down {
            at: at(x),
            row: ROW,
        },
        value,
    );
    rating.on(Input::Up(at(x)), value)
}

fn to(score: f32) -> Change {
    Change { score: Some(score) }
}

const CLEARED: Option<Change> = Some(Change { score: None });

#[test]
fn stars_fill_up_to_the_score_with_a_part_for_a_fraction() {
    let fills = |score| [0, 1, 2, 3].map(|at| fill(score, at));
    assert_eq!(fills(2.5), [1.0, 1.0, 0.5, 0.0]);
    assert_eq!(fills(0.0), [0.0; 4]);
    assert!((fills(3.7)[3] - 0.7).abs() < 0.001);
}

#[test]
fn a_press_picks_the_star_or_half_under_it() {
    let mut whole = Rating::new(Scale::new(5));
    assert_eq!(press(&mut whole, 51.0, None), Some(to(3.0)));
    let mut half = Rating::new(Scale::new(5).half(true));
    assert_eq!(press(&mut half, 51.0, None), Some(to(2.5)));
    assert_eq!(press(&mut half, 69.0, None), Some(to(3.0)));
    assert_eq!(press(&mut half, 11.0, None), Some(to(0.5)));
    assert_eq!(press(&mut half, 300.0, None), None);
}

#[test]
fn a_mirrored_row_counts_from_the_right() {
    let mut rating = Rating::new(Scale::new(5).half(true));
    let row = Row { rtl: true, ..ROW };
    rating.on(Input::Hover { at: at(109.0), row }, None);
    assert_eq!(rating.previewing(), Some(0.5));
    rating.on(Input::Hover { at: at(11.0), row }, None);
    assert_eq!(rating.previewing(), Some(5.0));
}

#[test]
fn the_pointer_previews_and_leaving_shows_the_saved_score() {
    let mut rating = Rating::new(Scale::new(5));
    let over = Input::Hover {
        at: at(91.0),
        row: ROW,
    };
    assert_eq!(rating.on(over, Some(2.0)), None);
    assert_eq!((rating.shown(Some(2.0)), rating.dragging()), (5.0, false));
    rating.on(Input::Leave, Some(2.0));
    assert_eq!((rating.previewing(), rating.shown(Some(2.0))), (None, 2.0));
    assert_eq!(rating.shown(Some(3.7)), 3.7);
    assert_eq!(rating.shown(Some(f32::NAN)), 0.0);
}

#[test]
fn a_drag_previews_and_picks_where_it_ends() {
    let mut rating = Rating::new(Scale::new(5));
    let down = Input::Down {
        at: at(11.0),
        row: ROW,
    };
    rating.on(down, None);
    rating.on(Input::Move(at(75.0)), None);
    assert_eq!(rating.shown(None), 4.0);
    assert_eq!(rating.on(Input::Key(Key::More), None), None);
    assert_eq!(rating.on(Input::Up(at(91.0)), None), Some(to(5.0)));

    rating.on(down, Some(2.0));
    assert_eq!(rating.on(Input::Up([75.0, 90.0]), Some(2.0)), None);
    assert!(!rating.dragging());

    rating.on(down, Some(2.0));
    assert_eq!(rating.on(Input::Cancel, Some(2.0)), None);
    assert_eq!(rating.on(Input::Up(at(11.0)), Some(2.0)), None);
}

#[test]
fn pressing_the_saved_score_clears_it_where_that_is_allowed() {
    let mut rating = Rating::new(Scale::new(5).clearable(true));
    let over = Input::Hover {
        at: at(51.0),
        row: ROW,
    };
    rating.on(over, Some(3.0));
    assert_eq!(press(&mut rating, 51.0, Some(3.0)), CLEARED);
    rating.on(over, None);
    assert_eq!(rating.shown(None), 0.0, "the stars stay empty");
    rating.on(
        Input::Hover {
            at: at(71.0),
            row: ROW,
        },
        None,
    );
    assert_eq!(rating.shown(None), 4.0);
    rating.on(over, None);
    assert_eq!(rating.shown(None), 3.0);

    let mut kept = Rating::new(Scale::new(5));
    assert_eq!(press(&mut kept, 51.0, Some(3.0)), None);
    assert_eq!(kept.on(Input::Clear, Some(3.0)), None);
}

#[test]
fn keys_step_like_a_slider() {
    let whole = Scale::new(5);
    let open = whole.clearable(true);
    let cases = [
        (whole, None, Key::More, Some(to(1.0))),
        (whole, None, Key::Less, None),
        (whole, None, Key::Home, None),
        (whole, None, Key::End, Some(to(5.0))),
        (whole, Some(3.0), Key::More, Some(to(4.0))),
        (whole, Some(1.0), Key::Less, None),
        (whole, Some(4.0), Key::Home, Some(to(1.0))),
        (whole, Some(5.0), Key::More, None),
        (open, Some(1.0), Key::Less, CLEARED),
        (open, Some(4.0), Key::Home, CLEARED),
        (open, None, Key::Home, None),
        (whole.half(true), Some(3.0), Key::More, Some(to(3.5))),
        (whole.half(true), Some(3.0), Key::MoreLarge, Some(to(4.0))),
        (whole.half(true), Some(0.5), Key::Less, None),
    ];
    for (scale, value, key, want) in cases {
        let got = Rating::new(scale).on(Input::Key(key), value);
        assert_eq!(got, want, "{scale:?} {value:?} {key:?}");
    }
}

#[test]
fn an_exact_score_lands_on_the_nearest_one_offered() {
    let mut half = Rating::new(Scale::new(5).half(true));
    assert_eq!(half.on(Input::Set(4.3), None), Some(to(4.5)));
    assert_eq!(half.on(Input::Set(9.0), None), Some(to(5.0)));
    assert_eq!(half.on(Input::Set(0.0), Some(2.0)), Some(to(0.5)));
    assert_eq!(half.on(Input::Set(2.1), Some(2.0)), None);
    assert_eq!(half.on(Input::Set(f32::NAN), Some(2.0)), None);
    let mut open = Rating::new(Scale::new(5).clearable(true));
    assert_eq!(open.on(Input::Set(0.0), Some(2.0)), CLEARED);
}

#[test]
fn a_new_scale_ends_a_press_and_an_empty_one_offers_nothing() {
    let mut rating = Rating::new(Scale::new(5));
    rating.on(
        Input::Down {
            at: at(51.0),
            row: ROW,
        },
        None,
    );
    rating.set_scale(Scale::new(5));
    assert!(rating.dragging());
    rating.set_scale(Scale::new(3));
    assert!(!rating.dragging());

    let mut none = Rating::new(Scale::new(0));
    assert_eq!(press(&mut none, 51.0, None), None);
    assert_eq!(none.on(Input::Key(Key::More), None), None);
    assert_eq!(none.on(Input::Set(3.0), None), None);
}

#[test]
fn scores_read_as_words() {
    assert_eq!(value_text(Some(3.0), 5), "3 of 5 stars");
    assert_eq!(value_text(Some(3.7), 5), "3.7 of 5 stars");
    assert_eq!(value_text(Some(3.666), 5), "3.7 of 5 stars");
    assert_eq!(value_text(Some(1.0), 1), "1 of 1 star");
    assert_eq!(value_text(None, 5), "No rating");
}

#[test]
fn a_key_shows_the_saved_score_below_a_resting_pointer() {
    let mut rating = Rating::new(Scale::new(5).clearable(true));
    for input in [Input::Key(Key::More), Input::Set(1.0), Input::Clear] {
        rating.on(Input::Leave, None);
        rating.on(
            Input::Hover {
                at: at(80.0),
                row: ROW,
            },
            Some(2.0),
        );
        assert_eq!(rating.previewing(), Some(4.0));
        assert!(rating.on(input, Some(2.0)).is_some());
        assert_eq!(rating.previewing(), None);
        rating.on(
            Input::Hover {
                at: at(82.0),
                row: ROW,
            },
            Some(2.0),
        );
        assert_eq!(rating.previewing(), None, "still on the same star");
        rating.on(
            Input::Hover {
                at: at(15.0),
                row: ROW,
            },
            Some(2.0),
        );
        assert_eq!(rating.previewing(), Some(1.0));
    }
}
