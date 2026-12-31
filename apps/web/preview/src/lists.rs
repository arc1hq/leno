use crate::{State, fields::field_width, samples};
use leno_rune::button;
use leno_rune_ui::{
    Autocomplete, ButtonKind, Combobox, Command, CommandDialog, Controls, Kbd, Listbox,
    autocomplete, combobox,
    command::{self, Palette},
    label,
    listbox::{self, Item, Row},
    theme::{SPACE, TYPE},
};
use rune::{El, KeyEvent, LiveRegion, Tx, row};

#[cfg(test)]
mod tests;

pub struct Lists {
    pub(super) language: listbox::Model,
    pub(super) tags: combobox::Model,
    pub(super) typed: autocomplete::Model,
    pub(super) palette: Palette,
    pub(super) ran: &'static str,
}

impl Default for Lists {
    fn default() -> Self {
        Self {
            language: listbox::Model::single(Some("en".into())),
            tags: combobox::Model::multiple(vec!["design".into(), "docs".into()]),
            typed: autocomplete::Model::default(),
            palette: Palette::new("commands"),
            ran: "",
        }
    }
}

impl Lists {
    pub fn dismiss(&mut self, tx: &mut Tx) {
        self.tags.close(&tags(), tx);
        self.typed.close(&languages(), tx);
        self.palette.close(tx);
    }

    /// Open the palette with Command-K, or Ctrl-K where that is the shortcut key.
    pub fn shortcut(&mut self, key: &KeyEvent, tx: &mut Tx) -> bool {
        let pressed = key.is_command('k');
        if pressed && !tx.key_repeat() {
            self.palette.toggle(tx);
        }
        pressed
    }
}

fn languages() -> [Row<'static, String>; 7] {
    samples::LANGUAGES
        .map(|(key, label, enabled)| Row::Item(Item::new(key.into(), label).enabled(enabled)))
}

fn tags() -> [Row<'static, String>; 6] {
    samples::TAGS.map(|(key, label)| Row::Item(Item::new(key.into(), label)))
}

fn commands() -> Vec<command::Item<'static>> {
    let groups = samples::COMMANDS.iter().enumerate();
    groups
        .flat_map(|(group, (_, items))| {
            items.iter().map(move |(key, name, words, keys)| {
                command::Item::new(*key, name)
                    .keywords(words)
                    .keys(keys)
                    .group(group)
            })
        })
        .collect()
}

pub fn listbox(s: &State) -> El {
    let list = Listbox::new("language", "Language")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.lists.language,
            &languages(),
            |s: &mut State, event, tx| {
                s.lists.language.on("language", event, &languages(), tx);
            },
        );
    row().w(220.0).child(list)
}

pub fn combobox(s: &State) -> El {
    Combobox::new("tags", "Tags")
        .placeholder("Add tags")
        .clear("Clear tags")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.lists.tags,
            &tags(),
            |s: &mut State| &mut s.lists.tags,
            |s, input, tx| {
                s.lists.tags.on("tags", input, &tags(), tx);
            },
        )
        .max_w(field_width(s))
}

pub fn autocomplete(s: &State) -> El {
    Autocomplete::new("spoken", "Language")
        .placeholder("Start typing")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.lists.typed,
            &languages(),
            |s: &mut State| &mut s.lists.typed,
            |s, input, tx| {
                s.lists.typed.on("spoken", input, &languages(), tx);
            },
        )
        .max_w(field_width(s))
}

pub fn command(s: &State) -> El {
    let controls = Controls::new(s.theme).disabled(s.disabled);
    let face = controls
        .button_face("search-commands", "Search commands", ButtonKind::Outline)
        .child(Kbd::new(s.theme, &["⌘", "K"]).build().a11y_hidden());
    let open = button::bind(face, controls_status(s), |s: &mut State, tx| {
        s.lists.palette.open(tx);
    });
    let groups = samples::COMMANDS.map(|(name, _)| name);
    let dialog = CommandDialog::new(Command::new("commands", "Commands").groups(&groups)).build(
        s.theme,
        &s.lists.palette,
        &commands(),
        |s: &mut State| &mut s.lists.palette,
        |s, input, tx| {
            let items = commands();
            if let Some(run) = s.lists.palette.on(input, &items, tx) {
                let item = items.iter().find(|item| item.key == run);
                s.lists.ran = item.map_or("", |item| item.label);
            }
        },
    );
    let gap = if s.lists.ran.is_empty() {
        0.0
    } else {
        SPACE.group
    };
    let ran = label(s.lists.ran, TYPE.body, s.theme.muted)
        .pl(gap)
        .min_w(0.0)
        .shrink()
        .truncate()
        .live_region(LiveRegion::Polite);
    row()
        .max_w_full()
        .px(SPACE.stack)
        .center_y()
        .child(open)
        .child(ran)
        .child(dialog)
}

fn controls_status(s: &State) -> leno_rune_ui::Status {
    if s.disabled {
        leno_rune_ui::Status::Disabled
    } else {
        leno_rune_ui::Status::Enabled
    }
}
