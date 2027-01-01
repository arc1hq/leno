//! Demos of the fields that take mentions and messages.
use crate::{
    State, samples,
    uploads::{Stage, TICK, Uploads},
};
use leno_rune_ui::{
    Composer, FileItem, ScrollArea, Textarea, TokenInput, TriggerMenu, composer,
    file_input::{Chosen, Rules},
    label, scroll_area,
    theme::{SPACE, TYPE},
    token_input::{self, Token, TokenText},
    trigger_menu::{self, Boundary, Choice, Input, Item, Rule, rows},
};
use rune::{Cx, El, Icon, LiveRegion, Pixels, TextEdit, Tx, col, row};

#[cfg(test)]
pub mod tests;

pub struct Chats {
    pub(super) comment: TextEdit,
    pub(super) menu: trigger_menu::Model,
    pub(super) ran: &'static str,
    pub(super) filter: TextEdit,
    pub(super) tokens: trigger_menu::Model,
    pub(super) composer: composer::Model,
    pub(super) people: trigger_menu::Model,
    pub(super) files: Uploads<Pixels>,
    pub(super) refused: String,
    scroll: scroll_area::Model,
    /// What was said, and whether the reader said it.
    pub(super) messages: Vec<(bool, String)>,
    /// How many words of the answer are there, and when the next one comes.
    pub(super) answer: Option<(usize, f64)>,
    upload_due: f64,
}

impl Default for Chats {
    fn default() -> Self {
        Self {
            comment: TextEdit::new(""),
            menu: trigger_menu::Model::new([
                Rule::new("@"),
                Rule::new("/").boundary(Boundary::Start),
            ]),
            ran: "",
            filter: token_input::editor(TokenText::decode(samples::FILTER)),
            tokens: trigger_menu::Model::new([Rule::new("@"), Rule::new("#")]),
            composer: composer::Model::new("message"),
            people: trigger_menu::Model::new([Rule::new("@")]),
            files: Uploads::new([
                ("harbor.jpg", 2_400_000, None, Stage::Runs(28)),
                ("tickets.pdf", 310_000, None, Stage::Failed),
            ]),
            refused: String::new(),
            scroll: scroll_area::Model::new(),
            messages: vec![(false, samples::GREETING.into())],
            answer: None,
            upload_due: 0.,
        }
    }
}

impl Chats {
    pub fn dismiss(&mut self, tx: &mut Tx) {
        let menus = [&mut self.menu, &mut self.tokens, &mut self.people];
        for (menu, id) in menus.into_iter().zip(["suggestions", "filters", "people"]) {
            menu.on(id, Input::Blur, &[], tx);
        }
    }

    /// Move the uploads and the answer on.
    pub fn poll(&mut self, moves: bool, tx: &mut Tx) -> bool {
        let now = tx.clock();
        let uploads = self.files.runs(moves) && tick(&mut self.upload_due, now, tx);
        if uploads {
            self.files.tick();
        }
        let Some((words, due)) = self.answer else {
            return uploads;
        };
        if now < due {
            tx.wake_at(due);
            return uploads;
        }
        let text = samples::answer(words + 1);
        self.answer = text.is_some().then_some((words + 1, now + samples::WORD));
        tx.wake_at(now + samples::WORD);
        if words == 0 {
            self.messages.push((false, String::new()));
        }
        if let Some((_, last)) = self.messages.last_mut() {
            *last = text.unwrap_or_else(|| samples::ANSWER.into());
        }
        tx.scroll_to_bottom("chat");
        true
    }

    fn ask(&mut self, message: &TokenText, tx: &mut Tx) -> bool {
        let mut text = message.label().trim().to_owned();
        for file in std::mem::take(&mut self.files.files) {
            text = format!("{text}\n{}", file.name);
        }
        self.messages.push((true, text.trim().to_owned()));
        self.answer = Some((0, tx.clock() + samples::THINKING));
        self.refused.clear();
        tx.scroll_to_bottom("chat");
        true
    }
}

/// Whether an upload moves now. Wakes the app for the next time.
pub fn tick(due: &mut f64, now: f64, tx: &mut Tx) -> bool {
    let moves = now >= *due && *due > 0.;
    if moves || *due <= 0. || *due > now + TICK {
        *due = now + TICK;
    }
    tx.wake_at(*due);
    moves
}

/// A row for each file.
pub fn items(files: &Uploads<Pixels>) -> impl Iterator<Item = FileItem> + '_ {
    files.files.iter().map(|file| {
        let item = FileItem::new(&*file.key, &*file.name).size(file.size);
        let item = match &file.image {
            Some(image) => item.preview(image),
            None => item,
        };
        match file.stage {
            Stage::Done => item,
            Stage::Runs(percent) => item.progress(Some(f64::from(percent))),
            Stage::Failed => item.failed(samples::UPLOAD_FAILED),
        }
    })
}

/// Add the files that fit. Returns why the others do not.
pub fn add(files: &mut Uploads<Pixels>, chosen: Chosen) -> String {
    for file in chosen.files {
        files.add(file.name().into(), file.size().unwrap_or_default(), None);
    }
    let refused = chosen.refused.iter();
    let refused = refused.map(|file| format!("{}: {}", file.name, file.words));
    refused.collect::<Vec<_>>().join("\n")
}

fn people() -> Vec<Item<'static>> {
    let people = samples::CREW.iter();
    people
        .map(|(key, name, work)| Item::new(*key, name).description(work))
        .collect()
}

fn person(key: &str) -> Option<Token> {
    let found = samples::CREW.iter().find(|(id, ..)| *id == key);
    found.map(|(id, name, _)| Token::new("person", *id, *name))
}

/// The list for the trigger that someone typed: people or commands.
fn suggestions(menu: &trigger_menu::Model) -> Vec<Item<'static>> {
    match menu.active().map(|found| found.rule) {
        Some(0) => people(),
        Some(_) => samples::ACTIONS
            .iter()
            .map(|(key, name, words, _)| Item::new(*key, name).keywords(words))
            .collect(),
        None => Vec::new(),
    }
}

fn on_suggestion(s: &mut State, input: Input<String>, tx: &mut Tx) {
    let chats = &mut s.chats;
    let items = suggestions(&chats.menu);
    let Some(Choice { key, found }) = chats.menu.on("suggestions", input, &rows(&items), tx) else {
        return;
    };
    if let Some(action) = samples::ACTIONS.iter().find(|(id, ..)| *id == key) {
        chats.ran = action.3;
        token_input::replace(&mut chats.comment, found.range, "");
    } else if let Some(person) = person(&key) {
        let text = format!("@{}", person.label);
        chats.menu.insert(&mut chats.comment, &found, text.as_str());
    }
}

pub fn trigger_menu(s: &State, cx: &mut Cx<State>) -> El {
    let chats = &s.chats;
    let items = suggestions(&chats.menu);
    let menu = TriggerMenu::new("suggestions", "Suggestions");
    let bind = menu.field(
        &chats.menu,
        &items,
        |s: &mut State| &mut s.chats.comment,
        |s| &mut s.chats.menu,
        on_suggestion,
    );
    let field = Textarea::new("comment", "Comment")
        .placeholder("Type @ for people or / for commands")
        .rows(2)
        .status(chats.ran)
        .disabled(s.disabled)
        .bind(&bind)
        .build(
            s.theme,
            &chats.comment,
            |s: &mut State| &mut s.chats.comment,
            |s, _, _| s.chats.ran = "",
        );
    let list = menu.build(
        s.theme,
        &chats.menu,
        &items,
        ("comment", cx.caret("comment")),
        |s: &mut State| &mut s.chats.menu,
        on_suggestion,
    );
    col().w(wide(s, 320.)).h(220.).child(field).child(list)
}

/// A width that leaves room at the sides of the stage.
pub fn wide(s: &State, most: f32) -> f32 {
    (s.stage.get().0 - 2. * SPACE.group).clamp(0., most)
}

/// The list for the trigger that someone typed: people or tags.
fn filters(menu: &trigger_menu::Model) -> Vec<Item<'static>> {
    match menu.active().map(|found| found.rule) {
        Some(0) => people(),
        Some(_) => samples::TAGS
            .iter()
            .map(|(key, name)| Item::new(*key, name))
            .collect(),
        None => Vec::new(),
    }
}

fn on_filter(s: &mut State, input: Input<String>, tx: &mut Tx) {
    let chats = &mut s.chats;
    let items = filters(&chats.tokens);
    let Some(choice) = chats.tokens.on("filters", input, &rows(&items), tx) else {
        return;
    };
    let tag = samples::TAGS.iter().find(|(key, _)| *key == choice.key);
    let token = match choice.found.rule {
        0 => person(&choice.key),
        _ => tag.map(|(key, name)| Token::new("tag", *key, *name)),
    };
    if let Some(token) = token {
        chats.tokens.insert(&mut chats.filter, &choice.found, token);
    }
}

fn token_icon(token: &Token) -> &'static Icon {
    if token.kind == "tag" { &HASH } else { &USER }
}

pub fn token_input(s: &State, cx: &mut Cx<State>) -> El {
    let chats = &s.chats;
    let items = filters(&chats.tokens);
    let menu = TriggerMenu::new("filters", "People and tags");
    let bind = menu.field(
        &chats.tokens,
        &items,
        |s: &mut State| &mut s.chats.filter,
        |s| &mut s.chats.tokens,
        on_filter,
    );
    let field = TokenInput::new("filter", "Filter")
        .placeholder("Type @ for people or # for tags")
        .icon(&|token| Some(token_icon(token)))
        .disabled(s.disabled)
        .bind(&bind)
        .build(
            s.theme,
            &chats.filter,
            |s: &mut State| &mut s.chats.filter,
            |_, _, _| {},
        );
    let list = menu.build(
        s.theme,
        &chats.tokens,
        &items,
        ("filter", cx.caret("filter")),
        |s: &mut State| &mut s.chats.tokens,
        on_filter,
    );
    let stored = token_input::value(&chats.filter).encode();
    let stored = label(format!("Stored as: {stored}"), TYPE.small, s.theme.muted);
    col()
        .w(wide(s, 360.))
        .h(220.)
        .gap(SPACE.stack)
        .child(field)
        .child(stored.wrap())
        .child(list)
}

fn on_mention(s: &mut State, input: Input<String>, tx: &mut Tx) {
    let chats = &mut s.chats;
    let items = people();
    let Some(choice) = chats.people.on("people", input, &rows(&items), tx) else {
        return;
    };
    if let Some(token) = person(&choice.key) {
        let edit = chats.composer.edit_mut();
        chats.people.insert(edit, &choice.found, token);
    }
}

pub fn composer(s: &State, cx: &mut Cx<State>) -> El {
    let chats = &s.chats;
    let items_of = people();
    let menu = TriggerMenu::new("people", "People");
    let bind = menu.field(
        &chats.people,
        &items_of,
        |s: &mut State| s.chats.composer.edit_mut(),
        |s| &mut s.chats.people,
        on_mention,
    );
    let rules = Rules::new()
        .accept(samples::ATTACHMENT_TYPES)
        .multiple()
        .max_size(10_000_000);
    let field = Composer::new("Message")
        .placeholder("Ask about a trip, or type @")
        .max_rows(3)
        .enter_adds_line(s.options.pick(0) == 1)
        .description(chats.files.advice())
        .error(chats.refused.as_str())
        .disabled(s.disabled)
        .bind(&bind)
        .files(rules, items(&chats.files), |s: &mut State, chosen, _| {
            s.chats.refused = add(&mut s.chats.files, chosen);
        })
        .on_remove(|s, key, _| s.chats.files.remove(key))
        .on_retry(|s, key, _| s.chats.files.retry(key))
        .answering(chats.answer.is_some(), |s, _| s.chats.answer = None)
        .build(
            s.theme,
            &chats.composer,
            |s| &mut s.chats.composer,
            |s, message, tx| s.chats.ask(&message, tx),
        );
    let list = menu.build(
        s.theme,
        &chats.people,
        &items_of,
        ("message", cx.caret("message")),
        |s: &mut State| &mut s.chats.people,
        on_mention,
    );
    col()
        .w(wide(s, 480.))
        .h(s.stage.get().1 - 2. * SPACE.group)
        .gap(SPACE.group)
        .child(conversation(s))
        .child(col().w_full().child(field).child(list))
}

fn conversation(s: &State) -> El {
    let t = s.theme;
    let thinking = matches!(s.chats.answer, Some((0, _)));
    let bubble = |(mine, text): &(bool, String)| {
        let ink = if *mine { t.ink } else { t.muted };
        let words = label(text.as_str(), TYPE.body, ink).wrap();
        let words = if *mine {
            col()
                .max_w(300.)
                .px(SPACE.group)
                .py(SPACE.stack)
                .radius(t.radii.xl)
                .fill(t.soft)
                .child(words)
        } else {
            col().w_full().child(words)
        };
        let line = row().w_full();
        if *mine { line.justify_end() } else { line }.child(words)
    };
    let busy = thinking.then(|| label("Thinking", TYPE.body, t.muted));
    // A screen reader hears the answer once it is whole.
    let said = s.chats.answer.is_none().then(|| s.chats.messages.last());
    let said = said.flatten().filter(|(mine, _)| !mine);
    let said = said.map(|(_, text)| {
        col()
            .absolute(0., 0.)
            .role("status")
            .label(text.as_str())
            .live_region(LiveRegion::Polite)
    });
    let messages = col()
        .w_full()
        .gap(SPACE.group)
        .children(s.chats.messages.iter().map(bubble))
        .children(busy)
        .children(said);
    let area = ScrollArea::new(t)
        .label("Conversation")
        .build("chat", &s.chats.scroll, messages);
    row()
        .key("conversation")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .child(area.h_full())
}

// From Phosphor Icons, like the ones in the kit.
static USER: Icon = Icon {
    name: "ph-user",
    view: 256.,
    body: r#"<path fill="currentColor" d="M230.92,212c-15.23-26.33-38.7-45.21-66.09-54.16a72,72,0,1,0-73.66,0C63.78,166.78,40.31,185.66,25.08,212a8,8,0,1,0,13.85,8c18.84-32.56,52.14-52,89.07-52s70.23,19.44,89.07,52a8,8,0,1,0,13.85-8ZM72,96a56,56,0,1,1,56,56A56.06,56.06,0,0,1,72,96Z"/>"#,
};
static HASH: Icon = Icon {
    name: "ph-hash",
    view: 256.,
    body: r#"<path fill="currentColor" d="M224,88H175.4l8.47-46.57a8,8,0,0,0-15.74-2.86l-9,49.43H111.4l8.47-46.57a8,8,0,0,0-15.74-2.86L95.14,88H48a8,8,0,0,0,0,16H92.23L83.5,152H32a8,8,0,0,0,0,16H80.6l-8.47,46.57a8,8,0,0,0,6.44,9.3A7.79,7.79,0,0,0,80,224a8,8,0,0,0,7.86-6.57l9-49.43H144.6l-8.47,46.57a8,8,0,0,0,6.44,9.3A7.79,7.79,0,0,0,144,224a8,8,0,0,0,7.86-6.57l9-49.43H208a8,8,0,0,0,0-16H163.77l8.73-48H224a8,8,0,0,0,0-16Zm-76.5,64H99.77l8.73-48h47.73Z"/>"#,
};
