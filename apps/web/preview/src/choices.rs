use crate::{
    Change, State,
    samples::{FILE_TYPES, FORMATS, IconPosition, RANGES},
};
use leno_rune::checkbox::Group;
use leno_rune_ui::theme::SPACE;
use leno_rune_ui::{ButtonKind, Controls, checkbox_group, radio_group};
use leno_rune_ui::{SegmentedControl, Status, ToggleGroup, icons, toggle};
use rune::{El, col, row};

#[cfg(test)]
mod tests;

pub struct Choices {
    continued: bool,
    history: u8,
    pub(super) paused: bool,
    pub(super) file_types: Group<&'static str>,
    appearance: usize,
    pub(super) range: String,
    muted: bool,
    pub(super) formats: toggle::Model,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            continued: false,
            history: 1,
            paused: false,
            file_types: Group::default(),
            appearance: 0,
            range: "week".into(),
            muted: false,
            formats: toggle::Model::multiple(vec!["bold".into()]),
        }
    }
}

fn controls(s: &State) -> Controls<'static> {
    Controls::new(s.theme).disabled(s.disabled)
}

pub fn button(s: &State) -> El {
    let options = s.options;
    let mut ui = controls(s).button_size(options.size);
    if options.loading && !s.disabled {
        ui = ui.status(Status::Busy);
    }
    let proceed = |s: &mut State, _: &mut rune::Tx| s.choices.continued = true;
    match options.icon {
        IconPosition::None => ui.button("continue", "Continue", options.kind, proceed),
        IconPosition::Start => {
            ui.button_with_icon("continue", "Continue", options.kind, &icons::PLUS, proceed)
        }
        IconPosition::End => ui.button_with_trailing_icon(
            "continue",
            "Continue",
            options.kind,
            &icons::PLUS,
            proceed,
        ),
    }
}

pub fn button_group(s: &State) -> El {
    let ui = controls(s);
    let history = s.choices.history;
    let undo = ui.disabled(s.disabled || history == 0).button(
        "undo",
        "Undo",
        ButtonKind::Outline,
        |s: &mut State, _| s.choices.history -= 1,
    );
    let redo = ui.disabled(s.disabled || history == 2).button(
        "redo",
        "Redo",
        ButtonKind::Outline,
        |s: &mut State, _| s.choices.history += 1,
    );
    ui.button_group("Edit history", [undo, redo])
}

pub fn switch(s: &State) -> El {
    controls(s)
        .switch(
            "auto-save",
            "Auto-save",
            !s.choices.paused,
            |s: &mut State, on, tx| s.queue(Change::AutoSave(on), tx),
        )
        .self_center()
}

pub fn checkbox(s: &State) -> El {
    let controls = controls(s);
    let checks = &s.choices.file_types;
    let all = controls.checkbox(
        "select-all",
        "Select all",
        checks.parent(&FILE_TYPES),
        |s: &mut State, _, _| s.choices.file_types.press_parent(&FILE_TYPES, &[]),
    );
    let items = col()
        .items_start()
        .gap(SPACE.stack)
        .pl(s.theme.sizes().choice.mark + SPACE.inline)
        .children(FILE_TYPES.into_iter().map(|name| {
            controls.checkbox(
                name,
                name,
                checks.is_checked(&name),
                move |s: &mut State, _, _| s.choices.file_types.press(&name),
            )
        }));
    checkbox_group("File types", [all, items])
}

pub fn radio(s: &State) -> El {
    let controls = controls(s);
    let options = ["System", "Light", "Dark"].into_iter().enumerate();
    radio_group(
        "Appearance",
        options.map(|(index, appearance)| {
            controls.radio(
                appearance,
                appearance,
                s.choices.appearance == index,
                move |s: &mut State, _| {
                    s.choices.appearance = index;
                },
            )
        }),
    )
}

pub fn toggle(s: &State) -> El {
    let mute = controls(s).toggle("mute", "Mute", s.choices.muted, |s: &mut State, on, _| {
        s.choices.muted = on;
    });
    let formats = FORMATS
        .into_iter()
        .fold(
            ToggleGroup::new(s.theme, "formats", "Text format"),
            |group, (key, label)| group.item(key, label),
        )
        .disabled(s.disabled)
        .build(&s.choices.formats, |s: &mut State, key, _| {
            s.choices.formats.on(toggle::Input::Press(key.into()));
        });
    row()
        .center_y()
        .gap(SPACE.section)
        .child(mute)
        .child(formats)
}

pub fn segmented_control(s: &State) -> El {
    let ranges = RANGES
        .into_iter()
        .fold(
            SegmentedControl::new(s.theme, "range", "Range"),
            |control, (key, label)| control.option(key, label),
        )
        .disabled(s.disabled)
        .build(&s.choices.range, |s: &mut State, key, tx| {
            s.queue(Change::Range(key.into()), tx);
        });
    col()
        .w_full()
        .max_w(crate::fields::field_width(s))
        .child(ranges)
}
