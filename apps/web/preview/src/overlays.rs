use crate::{
    State,
    samples::{self, PLACE_KINDS, PLACES},
};
use leno_rune::checkbox::Group;
use leno_rune_ui::{
    Avatar, AvatarSize, ButtonKind, ButtonSize, ContextMenu, Controls, Drawer, HoverCard, Menubar,
    checkbox_group,
    drawer::{self, SnapPoint, Snaps},
    dropdown,
    dropdown::Dropdown,
    hover_card, label,
    menubar::{self, Row},
    theme::{SPACE, TYPE},
};
use rune::{El, LiveRegion, col, el, row};

#[cfg(test)]
mod tests;

pub struct Overlays {
    pub(super) card: hover_card::Model,
    pub(super) filters: drawer::Model,
    pub(super) places: drawer::Model,
    pub(super) kinds: Group<&'static str>,
    pub(super) place: &'static str,
    pub(super) clip: Dropdown,
    pub(super) menus: menubar::Model,
    ran: &'static str,
    shown: [bool; 2],
}

impl Default for Overlays {
    fn default() -> Self {
        Self {
            card: hover_card::Model::new("card"),
            filters: drawer::model("drawer"),
            places: drawer::model("places"),
            kinds: Group::new(PLACE_KINDS.to_vec()),
            place: "",
            clip: dropdown("clip", samples::CLIP_ACTIONS.map(Row::item).into()),
            menus: menubar::Model::new("menus"),
            ran: "",
            shown: [true, false],
        }
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
impl Overlays {
    pub(super) fn dismiss(&mut self, tx: &mut rune::Tx) {
        use leno_rune::Reason;
        self.card.close(Reason::Disabled, tx);
        self.clip.close(Reason::Disabled, tx);
        self.menus.close(Reason::Disabled, tx);
        for drawer in [&mut self.filters, &mut self.places] {
            if drawer.is_open() {
                drawer.close(Reason::Disabled, tx);
            }
        }
    }
}

pub fn hover_card(s: &State) -> El {
    let t = s.theme;
    let (name, role, place) = samples::PROFILE;
    let link = Controls::new(t).disabled(s.disabled).button(
        "profile",
        name,
        ButtonKind::Link,
        |_: &mut State, _| {},
    );
    let lines = col()
        .child(label(name, TYPE.body_strong, t.ink))
        .child(label(role, TYPE.body, t.ink))
        .child(label(place, TYPE.body, t.muted));
    let card = row()
        .center_y()
        .gap(SPACE.group)
        .child(Avatar::new(t, name).size(AvatarSize::Lg).build())
        .child(lines);
    HoverCard::new(t, "profile", name)
        .disabled(s.disabled)
        .build(link, card, &s.overlays.card, |s: &mut State| {
            &mut s.overlays.card
        })
}

pub fn drawer(s: &State) -> El {
    let t = s.theme;
    let controls = Controls::new(t).disabled(s.disabled);
    let kinds = PLACE_KINDS.map(|kind| {
        let shown = s.overlays.kinds.is_checked(&kind);
        controls.checkbox(kind, kind, shown, move |s: &mut State, _, _| {
            s.overlays.kinds.press(&kind);
        })
    });
    let kinds = row().flex_wrap().gap(SPACE.group).children(kinds);
    let (title, description) = samples::FILTERS;
    let filters = Drawer::new(t, title, title, description, "Done")
        .disabled(s.disabled)
        .content(checkbox_group("Kinds", [kinds]))
        .build(&s.overlays.filters, |s: &mut State| &mut s.overlays.filters);

    let places = PLACES
        .iter()
        .filter(|place| s.overlays.kinds.is_checked(&place.kind));
    let lines = places.clone().map(|place| {
        let line = row()
            .w_full()
            .justify_between()
            .padding(SPACE.stack)
            .radius(t.radii.sm)
            .child(label(place.name, TYPE.body, t.ink))
            .child(label(place.away, TYPE.body, t.muted));
        if place.name == s.overlays.place {
            line.fill(t.item_highlight)
        } else {
            line
        }
    });
    // The map stays usable while only the heading of the drawer shows.
    let peek = SnapPoint::Points(samples::PEEK);
    let snaps = Snaps::new([peek, SnapPoint::Fraction(0.6), SnapPoint::Fraction(1.0)]);
    let (title, description) = samples::NEARBY;
    let nearby = Drawer::new(t, "Places", title, description, "Done")
        .snaps(snaps.modal_above(peek))
        .disabled(s.disabled)
        .content(col().children(lines))
        .build(&s.overlays.places, |s: &mut State| &mut s.overlays.places);

    let pins = places.map(|place| {
        let kind = if place.name == s.overlays.place {
            ButtonKind::Primary
        } else {
            ButtonKind::Outline
        };
        let pin = controls.button_size(ButtonSize::Xs).button(
            place.name,
            place.name,
            kind,
            |s: &mut State, _| {
                s.overlays.place = place.name;
            },
        );
        let (across, down) = place.at;
        el().pin(Some(across * s.stage.get().0), Some(down), None, None)
            .child(pin)
    });
    let triggers = row()
        .pin(Some(SPACE.card), Some(SPACE.card), None, None)
        .gap(SPACE.stack)
        .child(nearby)
        .child(filters);
    map(s).child(triggers).children(pins)
}

/// Streets, a park and a lake.
fn map(s: &State) -> El {
    let t = s.theme;
    let (width, height) = s.stage.get();
    let area = |[x, y, w, h]: [f32; 4]| {
        el().pin(Some(x * width), Some(y * height), None, None)
            .size(w * width, h * height)
    };
    el().w_full()
        .h_full()
        .clip_rounded(0.0)
        .fill(t.soft)
        .child(area(samples::PARK).fill(t.success_soft))
        .child(area(samples::LAKE).fill(t.info_soft))
        .children(samples::STREETS.map(|street| area(street).fill(t.well)))
}

pub fn context_menu(s: &State) -> El {
    let t = s.theme;
    let ran = s.overlays.ran;
    let said = label(ran, TYPE.body, t.ink)
        .key("ran")
        .role("status")
        .live_region(LiveRegion::Polite);
    let area = col()
        .w(260.0)
        .h(140.0)
        .center()
        .radius(t.radii.lg)
        .border(t.metrics.separator, t.border)
        .child(label("Right-click here", TYPE.body, t.muted))
        .children((!ran.is_empty()).then_some(said));
    let [cut, copy, paste, delete] = samples::CLIP_ACTIONS;
    ContextMenu::new(t, "Clip")
        .disabled(s.disabled)
        .shortcut(cut, "⌘X")
        .shortcut(copy, "⌘C")
        .shortcut(paste, "⌘V")
        .shortcut(delete, "⌫")
        .danger(delete)
        .build(
            area,
            &s.overlays.clip,
            |s: &mut State| &mut s.overlays.clip,
            |s, path, _| {
                let action = path.first().and_then(|at| samples::CLIP_ACTIONS.get(*at));
                s.overlays.ran = action.copied().unwrap_or_default();
            },
        )
}

pub fn menubar(s: &State) -> El {
    let share = vec![Row::item("Copy link"), Row::item("Email")];
    let file = vec![
        Row::item("New file"),
        Row::item("Open"),
        Row::submenu("Share", share),
        Row::separator(),
        Row::item("Print"),
    ];
    let edit = vec![
        Row::item("Undo"),
        Row::item("Redo").enabled(false),
        Row::separator(),
        Row::item("Copy"),
        Row::item("Paste"),
    ];
    let [sidebar, status] = s.overlays.shown;
    let view = vec![
        Row::checkbox("Sidebar", sidebar),
        Row::checkbox("Status bar", status),
    ];
    let bar = Menubar::new(s.theme, "menus", "Editor")
        .menu("File", file)
        .menu("Edit", edit)
        .menu("View", view)
        .shortcut("New file", "⌘N")
        .shortcut("Open", "⌘O")
        .shortcut("Print", "⌘P")
        .shortcut("Undo", "⌘Z")
        .shortcut("Redo", "⇧⌘Z")
        .shortcut("Copy", "⌘C")
        .shortcut("Paste", "⌘V")
        .disabled(s.disabled)
        .build(
            &s.overlays.menus,
            |s: &mut State| &mut s.overlays.menus,
            |s, menu, path, _| {
                let at = path.first().filter(|_| menu == 2);
                if let Some(shown) = at.and_then(|at| s.overlays.shown.get_mut(*at)) {
                    *shown = !*shown;
                }
            },
        );
    row().max_w_full().child(bar)
}
