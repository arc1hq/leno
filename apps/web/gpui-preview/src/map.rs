//! Drawers over a map that stays usable behind the smallest one.
use gpui::{AnyElement, App, Context, Hsla, SharedString, Window, div, prelude::*, px, relative};
use leno_gpui_ui::{
    ButtonKind, ButtonSize, CheckboxGroup, Drawer, Popup,
    drawer::{SnapPoint, Snaps},
    theme::{SPACE, TYPE},
    typography,
};

use super::{
    Gallery,
    samples::{self, PLACE_KINDS, PLACES},
};

pub struct Map {
    pub places: Popup,
    pub kinds: CheckboxGroup<&'static str>,
    pub place: SharedString,
}

impl Map {
    pub fn new(cx: &App) -> Self {
        Self {
            places: Popup::dialog("places", cx),
            kinds: CheckboxGroup::new(PLACE_KINDS.to_vec()),
            place: SharedString::default(),
        }
    }

    /// Whether the focus has to stay in the drawer.
    #[cfg(target_family = "wasm")]
    pub fn holds_focus(&self) -> bool {
        self.places.is_open() && !self.places.is_page_usable()
    }
}

pub fn drawer(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let controls = s.controls();
    let kinds = PLACE_KINDS.map(|kind| {
        controls.checkbox(
            kind,
            kind,
            s.map.kinds.is_checked(&kind),
            cx.listener(move |s, _, _, cx| {
                s.map.kinds.press(&kind);
                cx.notify();
            }),
        )
    });
    let kinds = div()
        .flex()
        .flex_wrap()
        .gap(px(SPACE.group))
        .children(kinds);
    let (title, description) = samples::FILTERS;
    let filters = Drawer::new(t, title, title, description, "Done")
        .disabled(s.disabled)
        .content(kinds)
        .build(&s.popup, window, cx);

    let places = PLACES
        .iter()
        .filter(|place| s.map.kinds.is_checked(&place.kind));
    let lines = places.clone().map(|place| {
        typography(div(), TYPE.body)
            .flex()
            .justify_between()
            .p(px(SPACE.stack))
            .rounded(px(t.radii.sm))
            .when(s.map.place == place.name, |el| el.bg(t.item_highlight))
            .child(place.name)
            .child(div().text_color(t.muted).child(place.away))
    });
    // The map stays usable while only the heading of the drawer shows.
    let peek = SnapPoint::Points(samples::PEEK);
    let snaps = Snaps::new([peek, SnapPoint::Fraction(0.6), SnapPoint::Fraction(1.)]);
    let (title, description) = samples::NEARBY;
    let nearby = Drawer::new(t, "Places", title, description, "Done")
        .snaps(snaps.modal_above(peek))
        .disabled(s.disabled)
        .content(div().children(lines))
        .build(&s.map.places, window, cx);

    let pins = places.map(|place| {
        let kind = if s.map.place == place.name {
            ButtonKind::Primary
        } else {
            ButtonKind::Outline
        };
        let pin = controls.button_size(ButtonSize::Xs).button(
            place.name,
            place.name,
            kind,
            cx.listener(|s, _, _, cx| {
                s.map.place = place.name.into();
                cx.notify();
            }),
        );
        let (across, down) = place.at;
        div()
            .absolute()
            .left(relative(across))
            .top(px(down))
            .debug_selector(|| place.name.into())
            .child(pin)
    });
    let triggers = div()
        .absolute()
        .top(px(SPACE.card))
        .left(px(SPACE.card))
        .flex()
        .gap(px(SPACE.stack))
        .child(nearby)
        .child(filters);
    map(s, window)
        .child(triggers)
        .children(pins)
        .into_any_element()
}

/// Streets, a park and a lake.
fn map(s: &Gallery, window: &Window) -> gpui::Div {
    let t = s.theme;
    let stage = window.viewport_size();
    let area = |[x, y, w, h]: [f32; 4], color: Hsla| {
        div()
            .absolute()
            .left(relative(x))
            .top(relative(y))
            .w(relative(w))
            .h(relative(h))
            .bg(color)
    };
    div()
        .relative()
        .w(stage.width)
        .h(stage.height)
        .overflow_hidden()
        .bg(t.soft)
        .child(area(samples::PARK, t.success_soft))
        .child(area(samples::LAKE, t.info_soft))
        .children(samples::STREETS.map(|street| area(street, t.well)))
}
