use crate::{
    State,
    samples::{self, VIEWS},
};
use leno_rune_ui::{
    ButtonKind, Controls, Menu, Panel, Tooltip,
    dropdown::{Dropdown, Row},
    panel::Popup,
    theme::SPACE,
    tooltip,
};
use rune::{Color, El, Shape, el, row};

#[cfg(test)]
mod tests;

pub struct Panels {
    menu: Dropdown,
    guide: Popup,
    details: Popup,
    alert: Popup,
    discarded: bool,
    pub(super) hint: tooltip::Model,
    pub(super) styles: [bool; 2],
}

impl Default for Panels {
    fn default() -> Self {
        let rows = VIEWS
            .into_iter()
            .enumerate()
            .map(|(i, name)| Row::radio(name, i == 0).close_on_click(true))
            .collect();
        Self {
            menu: leno_rune_ui::dropdown("view", rows).controlled(true),
            guide: leno_rune_ui::popover("popover"),
            details: leno_rune_ui::dialog("dialog"),
            alert: leno_rune_ui::alert_dialog("alert-dialog"),
            discarded: false,
            hint: tooltip::Model::new("hint"),
            styles: [false; 2],
        }
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
impl Panels {
    pub(super) fn dismiss(&mut self, tx: &mut rune::Tx) {
        use leno_rune::Reason;
        self.menu.close(Reason::Disabled, tx);
        self.hint.close(Reason::Disabled, tx);
        for popup in [&mut self.guide, &mut self.alert, &mut self.details] {
            if popup.is_open() {
                popup.close(Reason::Disabled, tx);
            }
        }
    }
}

fn view_icon(name: &str, ink: Color) -> El {
    let mut shape = Shape::new();
    for &rect in samples::view_icon(name) {
        shape = shape.rect(rect, ink);
    }
    el().size(16., 16.)
        .a11y_hidden()
        .shape(shape.view_box(16., 16.))
}

pub fn dropdown(s: &State) -> El {
    let menu = &s.panels.menu;
    let name = menu
        .rows()
        .iter()
        .find(|r| r.checked)
        .map_or(VIEWS[0], |r| r.label.as_str());
    Menu::new(s.theme, "View")
        .value(name)
        .leading(&|label| view_icon(label, s.theme.ink))
        .disabled(s.disabled)
        .view(
            menu,
            |s: &mut State| &mut s.panels.menu,
            |s, path, _| {
                s.panels.menu.accept(path);
            },
        )
}

pub fn popover(s: &State) -> El {
    Panel::new(
        s.theme,
        "Sharing options",
        "Link access",
        samples::GUIDE,
        "Got it",
    )
    .disabled(s.disabled)
    .popover(&s.panels.guide, |s: &mut State| &mut s.panels.guide)
}

pub fn dialog(s: &State) -> El {
    Panel::new(
        s.theme,
        "File details",
        "Project brief.pdf",
        samples::DETAILS,
        "Done",
    )
    .disabled(s.disabled)
    .dialog(&s.panels.details, |s: &mut State| &mut s.panels.details)
}

pub fn alert_dialog(s: &State) -> El {
    if s.panels.discarded {
        return Controls::new(s.theme).disabled(s.disabled).button(
            "restore",
            "Restore draft",
            ButtonKind::Outline,
            |s: &mut State, tx| {
                s.panels.discarded = false;
                tx.focus_when_shown("alert-dialog-trigger", tx.by_keys());
            },
        );
    }
    Panel::new(
        s.theme,
        "Discard draft",
        "Discard this draft?",
        samples::DISCARD,
        "Cancel",
    )
    .disabled(s.disabled)
    .alert_dialog(
        &s.panels.alert,
        |s: &mut State| &mut s.panels.alert,
        "discard",
        "Discard",
        |s, tx| {
            s.panels.discarded = true;
            tx.focus_when_shown("restore", tx.by_keys());
        },
    )
}

pub fn tooltip(s: &State) -> El {
    let controls = Controls::new(s.theme).disabled(s.disabled);
    let mut toolbar = row().gap(SPACE.stack);
    for (at, (key, name, text, shortcut)) in samples::STYLES.into_iter().enumerate() {
        let button = controls.button(key, name, ButtonKind::Outline, move |s: &mut State, _| {
            s.panels.styles[at] = !s.panels.styles[at];
        });
        toolbar = toolbar.child(Tooltip::new(s.theme, key, text).shortcut(shortcut).build(
            button,
            &s.panels.hint,
            |s: &mut State| &mut s.panels.hint,
        ));
    }
    toolbar
}
