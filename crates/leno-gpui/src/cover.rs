//! Lists that float over a panel but belong to a field inside it.

use std::rc::{Rc, Weak};

use gpui::{App, Global, Pixels, Point, Window, WindowId};

type Contains = dyn Fn(Point<Pixels>) -> bool;

/// Whether an open list covers a point of the window. Drop it once the list closes.
pub(crate) type Cover = Rc<Contains>;

#[derive(Default)]
struct Covers(Vec<(WindowId, Weak<Contains>)>);

impl Global for Covers {}

/// Keep a press on the list from counting as one outside the panel below it.
pub(crate) fn cover(
    contains: impl Fn(Point<Pixels>) -> bool + 'static,
    window: &Window,
    cx: &mut App,
) -> Cover {
    let cover: Cover = Rc::new(contains);
    let covers = &mut cx.default_global::<Covers>().0;
    covers.retain(|(_, cover)| cover.strong_count() > 0);
    covers.push((window.window_handle().window_id(), Rc::downgrade(&cover)));
    cover
}

/// Whether nothing opened over this window after `cover` and is still open.
pub(crate) fn is_newest(cover: &Cover, window: &Window, cx: &App) -> bool {
    let id = window.window_handle().window_id();
    let Some(covers) = cx.try_global::<Covers>() else {
        return true;
    };
    let mut open = covers.0.iter().rev();
    let newest = open.find(|(window, cover)| *window == id && cover.strong_count() > 0);
    newest.is_none_or(|(_, newest)| newest.ptr_eq(&Rc::downgrade(cover)))
}

pub(crate) fn is_covered(at: Point<Pixels>, window: &Window, cx: &App) -> bool {
    let id = window.window_handle().window_id();
    let Some(covers) = cx.try_global::<Covers>() else {
        return false;
    };
    let mut here = covers.0.iter().filter(|(window, _)| *window == id);
    here.any(|(_, cover)| cover.upgrade().is_some_and(|contains| contains(at)))
}
