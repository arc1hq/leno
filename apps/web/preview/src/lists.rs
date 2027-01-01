use crate::{State, fields::field_width, samples};
use leno_rune::{
    async_options::{AsyncOptions, Options, Page},
    button,
};
use leno_rune_ui::{
    Autocomplete, ButtonKind, Combobox, Command, CommandDialog, Controls, Kbd, Listbox,
    autocomplete, combobox,
    command::{self, Palette},
    label,
    listbox::{self, Item, Row},
    theme::{SPACE, TYPE},
};
use rune::{El, KeyEvent, LiveRegion, Tx, row};
use std::sync::atomic::AtomicBool;

#[cfg(test)]
mod tests;

pub struct Lists {
    pub(super) language: listbox::Model,
    pub(super) tags: combobox::Model,
    found: AsyncOptions<(String, String), ()>,
    pub(super) typed: autocomplete::Model,
    pub(super) palette: Palette,
    pub(super) ran: &'static str,
}

impl Default for Lists {
    fn default() -> Self {
        let mut tags = combobox::Model::multiple(Vec::new()).matching(combobox::Matching::External);
        tags.set(vec!["design".into(), "docs".into()], &known_tags());
        Self {
            language: listbox::Model::single(Some("en".into())),
            tags,
            found: tag_server(),
            typed: autocomplete::Model::default(),
            palette: Palette::new("commands"),
            ran: "",
        }
    }
}

impl Lists {
    pub fn dismiss(&mut self, tx: &mut Tx) {
        self.tags.close(&tag_rows(&self.found.state().items), tx);
        self.typed.close(&languages(), tx);
        self.palette.close(tx);
    }

    /// Pass the waker of the app, which draws a frame once an answer is there.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn set_waker(&mut self, waker: rune::Waker) {
        self.found.set_waker(waker);
    }

    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let changed = self.tags.poll(&mut self.found, tx);
        if changed {
            let rows = tag_rows(&self.found.state().items);
            self.tags
                .on("tags", combobox::Input::RowsChanged, &rows, tx);
        }
        changed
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

/// Stands in for a server.
fn load_tags() -> impl Fn(&str, usize) -> Result<Page<(String, String)>, ()> + Send + Sync {
    let fails = AtomicBool::new(true);
    move |query, page| {
        let (items, has_more) = samples::find_tags(query, page, &fails)?;
        Ok(Page { items, has_more })
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn tag_server() -> AsyncOptions<(String, String), ()> {
    let load = load_tags();
    AsyncOptions::new(Options::default(), move |query, page| {
        rune::task::sleep(std::time::Duration::from_secs_f64(samples::TAG_SECONDS));
        load(query, page)
    })
}

/// Nothing may wait in a browser, so there a timer answers.
#[cfg(target_arch = "wasm32")]
fn tag_server() -> AsyncOptions<(String, String), ()> {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = setTimeout)]
        fn set_timeout(run: JsValue, milliseconds: f64);
    }
    let load = load_tags();
    AsyncOptions::with_reply(Options::default(), move |query, page, reply| {
        let answer = load(query, page);
        let run = Closure::once_into_js(move || reply.send(answer));
        set_timeout(run, samples::TAG_SECONDS * 1000.0);
    })
}

fn tag_rows(tags: &[(String, String)]) -> Vec<Row<'_, String>> {
    let rows = tags.iter();
    rows.map(|(key, name)| Row::Item(Item::new(key.clone(), name)))
        .collect()
}

fn known_tags() -> [Row<'static, String>; 6] {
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
        .description(samples::TAG_HINT)
        .loading("Loading tags")
        .failed("Could not load tags", "Try again")
        .results(&|count| format!("{count} tags found"))
        .empty("No tags found")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.lists.tags,
            &tag_rows(&s.lists.found.state().items),
            |s: &mut State| &mut s.lists.tags,
            |s, input, tx| {
                let rows = tag_rows(&s.lists.found.state().items);
                s.lists.tags.on("tags", input, &rows, tx);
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
