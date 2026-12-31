use leno_rune::overlay;
use leno_rune_ui::{
    ButtonKind, Controls, Input, InputEvent, Panel, alert_dialog, panel::Popup, theme,
};
use rune::{AppSpec, Cx, El, TextEdit, col, row};

#[derive(Default)]
struct Preferences {
    name: String,
    autosave: bool,
}

struct Settings {
    name: TextEdit,
    autosave: bool,
    saved: Preferences,
    discard: Popup,
}

impl Settings {
    fn new() -> Self {
        Self {
            name: TextEdit::default(),
            autosave: false,
            saved: Preferences::default(),
            discard: alert_dialog("discard"),
        }
    }

    fn dirty(&self) -> bool {
        self.name.text.trim() != self.saved.name || self.autosave != self.saved.autosave
    }

    fn save(&mut self) {
        let name = self.name.text.trim();
        if !name.is_empty() {
            self.saved = Preferences {
                name: name.into(),
                autosave: self.autosave,
            };
        }
    }
}

fn view(state: &Settings, _: &mut Cx<Settings>) -> El {
    let colors = theme(false);
    let controls = Controls::new(colors);
    let dirty = state.dirty();
    let name = Input::new("name", "Project name")
        .placeholder("Enter a project name")
        .status(if dirty { "Edited" } else { "" })
        .build(
            colors,
            &state.name,
            |s: &mut Settings| &mut s.name,
            |s, event, _| {
                if event == InputEvent::Submit {
                    s.save();
                }
            },
        );
    let autosave = controls.switch(
        "autosave",
        "Auto-save",
        state.autosave,
        |s: &mut Settings, value, _| s.autosave = value,
    );
    let save = controls
        .disabled(!dirty || state.name.text.trim().is_empty())
        .button(
            "save",
            "Save",
            ButtonKind::Primary,
            |s: &mut Settings, tx| {
                s.save();
                tx.focus("name", tx.by_keys());
            },
        );
    let discard = Panel::new(
        colors,
        "Discard",
        "Discard changes?",
        "Your previous settings will be restored.",
        "Cancel",
    )
    .disabled(!dirty)
    .alert_dialog(
        &state.discard,
        |s: &mut Settings| &mut s.discard,
        "restore",
        "Discard",
        |s, tx| {
            s.name = TextEdit::new(s.saved.name.clone());
            s.autosave = s.saved.autosave;
            tx.focus_when_shown("name", tx.by_keys());
        },
    );
    let form = col()
        .w_full()
        .max_w(312.)
        .gap(20.)
        .child(name)
        .child(autosave)
        .child(row().gap(8.).child(discard).child(save));
    overlay::root(
        col()
            .w_full()
            .h_full()
            .padding(24.)
            .center()
            .fill(colors.bg)
            .child(form),
    )
}

fn main() {
    rune::run(AppSpec::new(
        "Project settings",
        (480., 340.),
        Settings::new,
        view,
    ));
}

#[cfg(test)]
mod tests;
