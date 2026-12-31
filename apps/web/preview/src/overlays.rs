use crate::{
    State,
    samples::{self, FILE_TYPES},
};
use leno_rune_ui::{
    Avatar, AvatarSize, ButtonKind, ContextMenu, Controls, Drawer, HoverCard, Menubar,
    checkbox_group, drawer, dropdown,
    dropdown::Dropdown,
    hover_card, label,
    menubar::{self, Row},
    theme::{SPACE, TYPE},
};
use rune::{El, LiveRegion, col, row};

#[cfg(test)]
mod tests;

pub struct Overlays {
    pub(super) card: hover_card::Model,
    pub(super) filters: drawer::Model,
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
        if self.filters.is_open() {
            self.filters.close(Reason::Disabled, tx);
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
    let (title, description) = samples::FILTERS;
    let controls = Controls::new(s.theme).disabled(s.disabled);
    let types = FILE_TYPES.map(|name| {
        let checked = s.choices.file_types.is_checked(&name);
        controls.checkbox(name, name, checked, move |s: &mut State, _, _| {
            s.choices.file_types.press(&name);
        })
    });
    let types = row().flex_wrap().gap(SPACE.group).children(types);
    Drawer::new(s.theme, title, title, description, "Done")
        .disabled(s.disabled)
        .content(checkbox_group("File types", [types]))
        .build(&s.overlays.filters, |s: &mut State| &mut s.overlays.filters)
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
