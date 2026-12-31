use crate::{Change, State, samples};
use leno_rune_ui::{
    ButtonKind, Controls, Density, Field, Input, InputEvent, Orientation, Select, Slider, Tabs,
    Textarea, label,
    select::{Item, Model, update},
    slider::{self, Steps},
    theme::{SPACE, TYPE},
};
use rune::{El, TextEdit, col, row};

#[cfg(test)]
mod tests;

pub struct Fields {
    name: TextEdit,
    confirmed: bool,
    comment: TextEdit,
    posted: bool,
    pub(super) access: Model,
    role: Option<usize>,
    submitted: bool,
    pub(super) tab: String,
    pub(super) volume: slider::Model,
    pub(super) price: slider::Model,
}

impl Default for Fields {
    fn default() -> Self {
        Self {
            name: TextEdit::default(),
            confirmed: false,
            comment: TextEdit::default(),
            posted: false,
            access: Model::default(),
            role: None,
            submitted: false,
            tab: "profile".into(),
            volume: slider::Model::new("volume", Steps::new(0.0, 100.0, 5.0), [40.0]),
            price: slider::Model::new("price", Steps::new(0.0, 500.0, 10.0), [100.0, 300.0]),
        }
    }
}

pub fn input(s: &State) -> El {
    Input::new("project-name", "Project name")
        .placeholder("e.g. Website redesign")
        .clear("clear-name", "Clear name")
        .status(if s.fields.confirmed { "Confirmed" } else { "" })
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.fields.name,
            |s: &mut State| &mut s.fields.name,
            |s, event, _| match event {
                InputEvent::Change => s.fields.confirmed = false,
                InputEvent::Submit => s.fields.confirmed = !s.fields.name.text.trim().is_empty(),
                InputEvent::Focus(_) => {}
            },
        )
        .max_w(field_width(s))
}

pub(super) fn field_width(s: &State) -> f32 {
    match s.theme.density {
        Density::Compact => 208.0,
        Density::Regular => 248.0,
    }
}

pub fn textarea(s: &State) -> El {
    Textarea::new("comment", "Comment")
        .placeholder("What should change?")
        .description("Visible to everyone on the project")
        .status(if s.fields.posted { "Posted" } else { "" })
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.fields.comment,
            |s: &mut State| &mut s.fields.comment,
            |s, event, _| match event {
                InputEvent::Change => s.fields.posted = false,
                InputEvent::Submit if !s.fields.comment.text.trim().is_empty() => {
                    s.fields.comment.clear();
                    s.fields.posted = true;
                }
                InputEvent::Submit | InputEvent::Focus(_) => {}
            },
        )
        .max_w(field_width(s))
}

fn access(chosen: Option<usize>) -> [Item<'static>; 3] {
    std::array::from_fn(|at| Item {
        label: samples::ROLES[at],
        chosen: chosen == Some(at),
        enabled: true,
    })
}

pub fn field(s: &State) -> El {
    let error = if s.fields.submitted && s.fields.role.is_none() {
        "Choose a role to continue"
    } else {
        ""
    };
    let select = Select::new("access", "Role")
        .placeholder("Choose a role")
        .error(error)
        .disabled(s.disabled)
        .width(field_width(s))
        .build(
            s.theme,
            &s.fields.access,
            &access(s.fields.role),
            |s: &mut State, input, tx| {
                let items = access(s.fields.role);
                if let Some(at) = update(&mut s.fields.access, "access", &items, input, tx) {
                    s.fields.role = Some(at);
                }
            },
        );
    let role = Field::new("access", "Role")
        .required(true)
        .description("Controls who can edit")
        .error(error)
        .disabled(s.disabled)
        .build(s.theme, select);
    let submit = Controls::new(s.theme).disabled(s.disabled).button(
        "invite",
        "Send invite",
        ButtonKind::Primary,
        |s: &mut State, tx| {
            s.fields.submitted = true;
            if s.fields.role.is_none() {
                tx.focus("access", tx.by_keys());
            }
        },
    );
    col()
        .w_full()
        .max_w(field_width(s))
        .items_start()
        .gap(SPACE.group)
        .child(role)
        .child(submit)
}

pub fn slider(s: &State) -> El {
    let heading = |name: &str, value: String| {
        row()
            .w_full()
            .justify_between()
            .a11y_hidden()
            .child(label(name, TYPE.body_strong, s.theme.ink))
            .child(label(value, TYPE.body, s.theme.muted))
    };
    let mut volume = s.fields.volume.clone();
    let mut price = s.fields.price.clone();
    volume.disabled = s.disabled;
    price.disabled = s.disabled;
    let range = price.values.iter().map(|v| samples::price(*v));
    let range = range.collect::<Vec<_>>().join(" – ");
    let level = Slider::new(s.theme, "Volume")
        .value_text(&samples::percent)
        .build(&volume, |s: &mut State, event, tx| {
            s.fields.volume.on(event, tx);
        });
    let limits = Slider::new(s.theme, "Price")
        .thumbs(&["Minimum", "Maximum"])
        .value_text(&samples::price)
        .build(&price, |s: &mut State, event, tx| {
            s.fields.price.on(event, tx);
        });
    col()
        .w_full()
        .max_w(field_width(s))
        .gap(SPACE.group)
        .child(heading("Volume", samples::percent(volume.values[0])))
        .child(level)
        .child(heading("Price", range))
        .child(limits)
}

pub fn tabs(s: &State) -> El {
    Tabs::new("settings", "Settings")
        .variant(s.options.tabs)
        .orientation(if s.options.vertical {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        })
        .tab("profile", "Profile")
        .tab("security", "Security")
        .tab("alerts", "Alerts")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.fields.tab,
            |key| {
                row()
                    .center()
                    .child(label(samples::description(key), TYPE.body, s.theme.muted).wrap())
            },
            |s: &mut State, key, tx| {
                s.queue(Change::Tab(key.to_owned()), tx);
            },
        )
        .max_w(if s.theme.density == Density::Compact {
            232.0
        } else {
            248.0
        })
}
