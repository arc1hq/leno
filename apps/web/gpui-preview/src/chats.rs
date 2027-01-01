//! Demos of the fields that take mentions and messages.
use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, Hsla, PathBuilder, Role, SharedString, Task, Window, canvas,
    div, point, prelude::*, px,
};
use leno_gpui_ui::{
    Composer, Editor, FileItem, ScrollArea, Textarea, TokenInput, TriggerMenu, composer,
    file_input::{Chosen, Rules},
    scroll_area,
    theme::{SPACE, TYPE},
    token_input::{InputEvent, Token, TokenText},
    trigger_menu::{self, Boundary, Event, Item, Rule},
    typography,
};

use super::{
    Gallery,
    media::{Photo, wide},
    samples,
    uploads::{Stage, TICK, Uploads},
};

pub struct Chats {
    pub comment: Entity<Editor>,
    pub menu: Entity<trigger_menu::Model>,
    pub ran: &'static str,
    pub filter: Entity<Editor>,
    tokens: Entity<trigger_menu::Model>,
    pub composer: composer::Model,
    people: Entity<trigger_menu::Model>,
    pub files: Uploads<Photo>,
    pub refused: SharedString,
    scroll: scroll_area::Model,
    /// What was said, and whether the reader said it.
    pub messages: Vec<(bool, SharedString)>,
    /// How many words of the answer are there, and the clock that adds them.
    pub answer: Option<(usize, Task<()>)>,
}

impl Chats {
    pub fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        let comment = cx.new(|cx| Editor::multiline("", window, cx));
        cx.subscribe(&comment, |s, _, event: &InputEvent, cx| {
            if *event == InputEvent::Change {
                s.chats.ran = "";
                cx.notify();
            }
        })
        .detach();
        let rules = [Rule::new("@"), Rule::new("/").boundary(Boundary::Start)];
        let menu = cx.new(|cx| trigger_menu::Model::new(&comment, rules, window, cx));
        cx.subscribe_in(&menu, window, Gallery::on_suggestion)
            .detach();

        let filter = cx.new(|cx| {
            let mut editor = Editor::new("", window, cx);
            editor.set_value(TokenText::decode(samples::FILTER), window, cx);
            editor
        });
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        let rules = [Rule::new("@"), Rule::new("#")];
        let tokens = cx.new(|cx| trigger_menu::Model::new(&filter, rules, window, cx));
        cx.subscribe_in(&tokens, window, |_, menu, event, window, cx| {
            choose_token(menu, event, window, cx);
        })
        .detach();

        let composer = composer::Model::new(window, cx);
        let rules = [Rule::new("@")];
        let people = cx.new(|cx| trigger_menu::Model::new(composer.editor(), rules, window, cx));
        cx.subscribe_in(&people, window, |_, menu, event, window, cx| {
            choose_token(menu, event, window, cx);
        })
        .detach();
        Self {
            comment,
            menu,
            ran: "",
            filter,
            tokens,
            composer,
            people,
            files: Uploads::new([
                ("harbor.jpg", 2_400_000, None, Stage::Runs(28)),
                ("tickets.pdf", 310_000, None, Stage::Failed),
            ]),
            refused: SharedString::default(),
            scroll: scroll_area::Model::new("chat", cx),
            messages: vec![(false, samples::GREETING.into())],
            answer: None,
        }
    }

    pub fn dismiss(&self, window: &mut Window, cx: &mut App) {
        for menu in [&self.menu, &self.tokens, &self.people] {
            menu.update(cx, |menu, cx| menu.close(window, cx));
        }
    }
}

/// Write the person or the tag as a token.
fn choose_token(
    menu: &Entity<trigger_menu::Model>,
    event: &Event,
    window: &mut Window,
    cx: &mut App,
) {
    let tag = samples::TAGS.iter().find(|(key, _)| *key == event.key);
    let token = match event.found.rule {
        0 => person(&event.key),
        _ => tag.map(|(key, name)| Token::new("tag", *key, *name)),
    };
    if let Some(token) = token {
        menu.update(cx, |menu, cx| menu.insert(&event.found, token, window, cx));
    }
}

fn people() -> Vec<Item> {
    let people = samples::CREW.iter();
    people
        .map(|(key, name, work)| Item::new(*key, *name).description(*work))
        .collect()
}

fn person(key: &str) -> Option<Token> {
    let found = samples::CREW.iter().find(|(id, ..)| *id == key);
    found.map(|(id, name, _)| Token::new("person", *id, *name))
}

/// A row for each file.
pub fn items(files: &Uploads<Photo>) -> impl Iterator<Item = FileItem> + '_ {
    files.files.iter().map(|file| {
        let item = FileItem::new(file.key.clone(), file.name.clone()).size(file.size);
        let item = match &file.image {
            Some(image) => item.preview(image.clone()),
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
pub fn add(files: &mut Uploads<Photo>, chosen: &Chosen) -> SharedString {
    for file in &chosen.files {
        files.add(file.name.to_string(), file.size, None);
    }
    let refused = chosen.refused.iter();
    let refused = refused.map(|file| format!("{}: {}", file.name, file.words));
    refused.collect::<Vec<_>>().join("\n").into()
}

impl Gallery {
    fn on_suggestion(
        &mut self,
        menu: &Entity<trigger_menu::Model>,
        event: &Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let action = samples::ACTIONS.iter().find(|(key, ..)| *key == event.key);
        if let Some((.., said)) = action {
            let range = event.found.range.clone();
            self.chats.comment.update(cx, |editor, cx| {
                editor.replace(range, "", window, cx);
            });
            // The text changed, which clears what the last command said.
            let said = *said;
            cx.defer_in(window, move |s, _, cx| {
                s.chats.ran = said;
                cx.notify();
            });
        } else if let Some(person) = person(&event.key) {
            let text = format!("@{}", person.label);
            menu.update(cx, |menu, cx| {
                menu.insert(&event.found, text.as_str(), window, cx);
            });
        }
    }

    /// Add the next word after a while, and the one after that.
    fn answer(&mut self, words: usize, cx: &mut Context<Self>) {
        let wait = if words == 0 {
            samples::THINKING
        } else {
            samples::WORD
        };
        let timer = cx
            .background_executor()
            .timer(Duration::from_secs_f64(wait));
        let next = cx.spawn(async move |this, cx| {
            timer.await;
            // The gallery is gone once its window closes.
            let _ = this.update(cx, |s, cx| {
                if words == 0 {
                    s.chats.messages.push((false, SharedString::default()));
                }
                let text = samples::answer(words + 1);
                let whole = text.is_none();
                if let Some((_, last)) = s.chats.messages.last_mut() {
                    *last = text.unwrap_or_else(|| samples::ANSWER.into()).into();
                }
                s.chats.scroll.handle().scroll_to_bottom();
                if whole {
                    s.chats.answer = None;
                } else {
                    s.answer(words + 1, cx);
                }
                cx.notify();
            });
        });
        self.chats.answer = Some((words, next));
    }

    fn ask(&mut self, message: &TokenText, cx: &mut Context<Self>) -> bool {
        let mut text = message.label().trim().to_owned();
        for file in std::mem::take(&mut self.chats.files.files) {
            text = format!("{text}\n{}", file.name);
        }
        let chats = &mut self.chats;
        chats.messages.push((true, text.trim().to_owned().into()));
        chats.refused = SharedString::default();
        chats.scroll.handle().scroll_to_bottom();
        self.answer(0, cx);
        cx.notify();
        true
    }

    /// Move the uploads on while there are any.
    pub fn run_uploads(&mut self, cx: &mut Context<Self>) {
        let animated = self.theme.motion_scale() > 0.;
        let runs = match self.slug {
            "composer" => self.chats.files.runs(animated),
            "file-input" => self.media.files.runs(animated),
            _ => false,
        };
        if !runs {
            self.uploading = None;
        } else if self.uploading.is_none() {
            let tick = Duration::from_secs_f64(TICK);
            self.uploading = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(tick).await;
                    let moved = this.update(cx, |s, cx| {
                        match s.slug {
                            "composer" => s.chats.files.tick(),
                            _ => s.media.files.tick(),
                        }
                        s.run_uploads(cx);
                        cx.notify();
                    });
                    if moved.is_err() {
                        return;
                    }
                }
            }));
        }
        cx.notify();
    }
}

pub fn trigger_menu(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let chats = &s.chats;
    let rule = chats.menu.read(cx).active().map(|found| found.rule);
    let items = match rule {
        Some(0) => people(),
        Some(_) => samples::ACTIONS
            .iter()
            .map(|(key, name, words, _)| Item::new(*key, *name).keywords(*words))
            .collect(),
        None => Vec::new(),
    };
    let field = Textarea::new("comment", "Comment")
        .placeholder("Type @ for people or / for commands")
        .rows(2)
        .status(chats.ran)
        .disabled(s.disabled)
        .build(s.theme, &chats.comment, window, cx);
    let menu = TriggerMenu::new("suggestions", "Suggestions").build(
        s.theme,
        &chats.menu,
        &items,
        window,
        cx,
    );
    div()
        .w(wide(window, 320.))
        .h(px(220.))
        .child(field)
        .child(menu)
        .into_any_element()
}

pub fn token_input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let chats = &s.chats;
    let rule = chats.tokens.read(cx).active().map(|found| found.rule);
    let items = match rule {
        Some(0) => people(),
        Some(_) => samples::TAGS
            .iter()
            .map(|(key, name)| Item::new(*key, *name))
            .collect(),
        None => Vec::new(),
    };
    let ink = s.theme.ink;
    let field = TokenInput::new("filter", "Filter")
        .placeholder("Type @ for people or # for tags")
        .icon(move |token| Some(token_icon(&token.kind, ink)))
        .disabled(s.disabled)
        .build(s.theme, &chats.filter, window, cx);
    let menu = TriggerMenu::new("filters", "People and tags").build(
        s.theme,
        &chats.tokens,
        &items,
        window,
        cx,
    );
    let stored = chats.filter.read(cx).value().encode();
    let stored = typography(div(), TYPE.small)
        .text_color(s.theme.muted)
        .child(format!("Stored as: {stored}"));
    div()
        .w(wide(window, 360.))
        .h(px(220.))
        .flex()
        .flex_col()
        .gap(px(SPACE.stack))
        .child(field)
        .child(stored)
        .child(menu)
        .into_any_element()
}

/// What the composer takes.
pub fn attachments() -> Rules {
    Rules::new()
        .accept(samples::ATTACHMENT_TYPES)
        .multiple()
        .max_size(10_000_000)
}

pub fn composer(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let chats = &s.chats;
    let choose = cx.listener(|s, chosen: &Chosen, _, cx| {
        s.chats.refused = add(&mut s.chats.files, chosen);
        s.run_uploads(cx);
    });
    let gallery = cx.weak_entity();
    let stop = move |_: &mut Window, cx: &mut App| {
        // The gallery is gone once its window closes.
        let _ = gallery.update(cx, |s, cx| {
            s.chats.answer = None;
            cx.notify();
        });
    };
    let hint = if s.media.dragging {
        "Drop to add"
    } else {
        "Ask about a trip, or type @"
    };
    let (dragging, edge) = (s.media.dragging, s.theme.focus);
    let field = Composer::new("message", "Message")
        .placeholder(hint)
        .max_rows(3)
        .enter_adds_line(s.options.pick(0) == 1)
        .description(chats.files.advice())
        .error(chats.refused.clone())
        .disabled(s.disabled)
        .style_box(|el| if dragging { el.border_color(edge) } else { el })
        .files(attachments(), items(&chats.files), choose)
        .on_remove(cx.listener(|s, key: &str, _, cx| {
            s.chats.files.remove(key);
            cx.notify();
        }))
        .on_retry(cx.listener(|s, key: &str, _, cx| {
            s.chats.files.retry(key);
            s.run_uploads(cx);
        }))
        .answering(chats.answer.is_some(), stop)
        .build(
            s.theme,
            &chats.composer,
            cx.processor(|s, message: TokenText, _, cx| s.ask(&message, cx)),
            window,
            cx,
        );
    let menu =
        TriggerMenu::new("people", "People").build(s.theme, &chats.people, &people(), window, cx);
    let height = window.viewport_size().height - px(2. * SPACE.group);
    div()
        .w(wide(window, 480.))
        .h(height)
        .flex()
        .flex_col()
        .gap(px(SPACE.group))
        .child(conversation(s, window, cx))
        .child(div().w_full().child(field).child(menu))
        .into_any_element()
}

fn conversation(s: &Gallery, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let (t, chats) = (s.theme, &s.chats);
    let thinking = matches!(chats.answer, Some((0, _)));
    let bubble = |(mine, text): &(bool, SharedString)| {
        let words = typography(div(), TYPE.body).child(text.clone());
        let line = div().flex().w_full();
        if *mine {
            let words = words
                .max_w(px(300.))
                .px(px(SPACE.group))
                .py(px(SPACE.stack))
                .rounded(px(t.radii.xl))
                .bg(t.soft)
                .text_color(t.ink);
            line.justify_end().child(words)
        } else {
            line.child(words.w_full().text_color(t.muted))
        }
    };
    let busy = thinking.then(|| {
        typography(div(), TYPE.body)
            .text_color(t.muted)
            .child("Thinking")
    });
    // A screen reader hears the answer once it is whole.
    let said = chats.answer.is_none().then(|| chats.messages.last());
    let said = said.flatten().filter(|(mine, _)| !mine);
    let said = said.map(|(_, text)| {
        div()
            .id("said")
            .absolute()
            .role(Role::Status)
            .aria_label(text.clone())
    });
    let messages = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(SPACE.group))
        .children(chats.messages.iter().map(bubble))
        .children(busy)
        .children(said);
    let area = ScrollArea::new(t).label("Conversation");
    area.build(&chats.scroll, messages, window, cx)
        .w_full()
        .flex_1()
        .min_h_0()
}

/// A number sign for tags and a person for people, on the grid of Phosphor Icons.
fn token_icon(kind: &str, ink: Hsla) -> AnyElement {
    let tag = kind == "tag";
    let paint = move |bounds: gpui::Bounds<gpui::Pixels>, (), window: &mut Window, _: &mut App| {
        let scale = bounds.size.width.as_f32() / 256.;
        let at = |x: f32, y: f32| bounds.origin + point(px(x * scale), px(y * scale));
        let mut path = PathBuilder::stroke(px(18. * scale));
        if tag {
            for [from, to] in [
                [(48., 96.), (224., 96.)],
                [(32., 160.), (208., 160.)],
                [(176., 40.), (144., 216.)],
                [(112., 40.), (80., 216.)],
            ] {
                path.move_to(at(from.0, from.1));
                path.line_to(at(to.0, to.1));
            }
        } else {
            let round = point(px(64. * scale), px(64. * scale));
            path.move_to(at(64., 96.));
            for x in [192., 64.] {
                path.arc_to(round, px(0.), false, true, at(x, 96.));
            }
            path.move_to(at(32., 216.));
            path.cubic_bezier_to(at(128., 160.), at(51., 183.), at(87., 160.));
            path.cubic_bezier_to(at(224., 216.), at(169., 160.), at(205., 183.));
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    };
    canvas(|_, _, _| (), paint).size_full().into_any_element()
}

/// Whether the button that asks for files is at this point. A press leaves the focus in the
/// text, so the place is all that tells: it is the first in the row at the bottom.
#[cfg(target_family = "wasm")]
pub fn attach_is_at(chats: &Chats, at: gpui::Point<gpui::Pixels>, window: &Window) -> bool {
    let stage = window.viewport_size();
    let left = at.x - (stage.width - wide(window, 480.)) / 2.;
    let has_line = !chats.files.advice().is_empty() || !chats.refused.is_empty();
    let below = if has_line { SPACE.section } else { 0. };
    let up = stage.height - px(SPACE.group + below) - at.y;
    let side = px(0.)..px(40.);
    side.contains(&left) && side.contains(&up)
}

/// Whether the button that asks for files has focus. It comes after the text.
#[cfg(target_family = "wasm")]
pub fn attach_is_focused(chats: &Chats, window: &mut Window, cx: &mut App) -> bool {
    let text = gpui::Focusable::focus_handle(chats.composer.editor(), cx);
    let Some(held) = window.focused(cx).filter(|held| *held != text) else {
        return false;
    };
    text.focus(window, cx);
    window.focus_next(cx);
    let button = window.focused(cx);
    held.focus(window, cx);
    button == Some(held)
}
