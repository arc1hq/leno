//! Clips on two tracks of a video, which run from left to right.
#![cfg(test)]

use std::rc::Rc;

use leno_rune::scroll_area;
use leno_rune::spans::{Axis, Change, Inset, Model, Scale, Sheet, Span, Spans, piece_key};
use rune::{Cx, Direction, El, Env, Key, Runtime, col, el, row};

const SECOND: f32 = 10.0;

struct Video {
    model: Model,
    clips: Vec<Span>,
    dir: Direction,
    changes: usize,
}

fn view(s: &Video, _: &mut Cx<Video>) -> El {
    let mut sheet = Sheet::new(
        Scale {
            max: 120.0,
            axis: Axis::Horizontal,
            overlap: false,
            ..Scale::default()
        },
        "picture",
    );
    sheet.tracks.push(("sound".into(), 1.0));
    sheet.draws = true;
    let parts = Spans {
        id: "video".into(),
        name: "Video".into(),
        item: "clip".into(),
        hint: String::new(),
        sheets: vec![sheet],
        spans: s.clips.clone(),
        disabled: false,
        inset: Inset::default(),
        label: Rc::new(|span| format!("{} on {}", span.id, span.track)),
        words: None,
        change: Some(Rc::new(|s: &mut Video, change: &Change, _| {
            s.changes += 1;
            let mut span = change.span.clone();
            s.clips.retain(|clip| clip.id != span.id);
            if span.id == leno_rune::spans::NEW {
                span.id = "added".into();
            }
            s.clips.push(span);
            Ok(())
        })),
        open: None,
    }
    .layout(&s.model, |s: &mut Video| &mut s.model);
    let pieces = parts.pieces(0);
    let pieces = pieces.iter().map(|piece| parts.span(el(), 0, piece));
    let surface = el().key("tracks").size(120.0 * SECOND, 80.0);
    let surface = parts
        .surface(surface, 0)
        .children(pieces.collect::<Vec<_>>());
    let content = row().child(surface);
    let scrolls = parts.view(
        el().w_full().h_full(),
        scroll_area::Axis::Horizontal,
        content,
    );
    let root = parts.root(el().size(400.0, 80.0)).child(scrolls);
    col().dir(s.dir).child(root)
}

fn open(dir: Direction) -> Runtime<Video> {
    let video = Video {
        model: Model::new(),
        clips: vec![
            Span::new("intro", "picture", 0.0, 10.0),
            Span::new("scene", "picture", 20.0, 30.0),
            Span::new("song", "sound", 5.0, 15.0),
        ],
        dir,
        changes: 0,
    };
    let mut rt = Runtime::new(video, view, (400.0, 200.0), Env::default());
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<Video>) {
    for _ in 0..3 {
        rt.frame(0.0);
    }
}

fn press(rt: &mut Runtime<Video>, keys: &[Key]) {
    for key in keys {
        rt.key(key.clone().into());
        settle(rt);
    }
}

fn swipe(rt: &mut Runtime<Video>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_move(from.0, from.1);
    rt.pointer_down(from.0, from.1);
    settle(rt);
    rt.pointer_move(to.0, to.1);
    settle(rt);
    rt.pointer_up(to.0, to.1);
    settle(rt);
}

fn clip(rt: &Runtime<Video>, id: &str) -> Option<(String, f64, f64)> {
    let clip = rt.state.clips.iter().find(|clip| clip.id == id)?;
    Some((clip.track.clone(), clip.start, clip.end))
}

fn on(track: &str, start: f64, end: f64) -> (String, f64, f64) {
    (track.to_owned(), start, end)
}

#[test]
fn a_clip_moves_along_and_between_tracks_and_both_ends_resize_it() {
    let mut rt = open(Direction::Ltr);
    swipe(&mut rt, (250.0, 20.0), (280.0, 60.0));
    assert_eq!(clip(&rt, "scene"), Some(on("sound", 23.0, 33.0)));
    swipe(&mut rt, (328.0, 60.0), (358.0, 60.0));
    assert_eq!(clip(&rt, "scene"), Some(on("sound", 23.0, 36.0)));
    swipe(&mut rt, (232.0, 60.0), (202.0, 60.0));
    assert_eq!(clip(&rt, "scene"), Some(on("sound", 20.0, 36.0)));
    swipe(&mut rt, (150.0, 20.0), (195.0, 20.0));
    assert_eq!(clip(&rt, "added"), Some(on("picture", 15.0, 20.0)));
    // The tracks allow no overlap.
    swipe(&mut rt, (50.0, 20.0), (180.0, 20.0));
    assert!(clip(&rt, "intro").is_some_and(|clip| clip.1 < 8.0));
}

#[test]
fn the_arrows_follow_the_tracks() {
    let mut rt = open(Direction::Ltr);
    press(&mut rt, &[Key::Tab, Key::Down]);
    assert_eq!(rt.state.model.active().as_deref(), Some("song"));
    press(&mut rt, &[Key::Up, Key::Right]);
    assert_eq!(rt.state.model.active().as_deref(), Some("scene"));
    let space = || Key::Text(" ".into());
    press(&mut rt, &[space(), Key::Down, Key::Right, Key::Enter]);
    assert_eq!(clip(&rt, "scene"), Some(on("sound", 21.0, 31.0)));
    // The view follows a clip that leaves it.
    press(&mut rt, &[space()]);
    press(&mut rt, &vec![Key::Right; 20]);
    press(&mut rt, &[Key::Enter]);
    assert_eq!(clip(&rt, "scene"), Some(on("sound", 41.0, 51.0)));
    assert!(rt.state.model.area().offset()[0] >= 110.0);
    assert_eq!(rt.state.changes, 2);
}

#[test]
fn a_drag_at_the_end_of_the_view_goes_on_from_either_side() {
    for dir in [Direction::Ltr, Direction::Rtl] {
        let mut rt = open(dir);
        let side = |x: f32| if dir == Direction::Rtl { 400.0 - x } else { x };
        let first = rt.presented(&piece_key("video", "intro", 0));
        let [x, _, w, _] = first.map_or_default(|found| found.0);
        assert!((side(x + w / 2.0) - 50.0).abs() < 0.5, "{dir:?} {x}");
        rt.pointer_move(side(250.0), 20.0);
        rt.pointer_down(side(250.0), 20.0);
        settle(&mut rt);
        rt.pointer_move(side(398.0), 20.0);
        for _ in 0..40 {
            rt.frame(1.0 / 60.0);
        }
        let offset = rt.state.model.area().offset()[0];
        assert!(offset > 100.0, "{dir:?} {offset}");
        rt.pointer_up(side(398.0), 20.0);
        settle(&mut rt);
        let start = clip(&rt, "scene").map_or(0.0, |clip| clip.1);
        let under = f64::from((offset + 398.0) / SECOND) - 5.0;
        // It lands where it was last drawn, a frame of scrolling earlier.
        assert!((start - under).abs() <= 2.5, "{dir:?} {start} {under}");
    }
}
