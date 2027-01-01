//! Demos of the controls that take text or offer options as someone types.
use std::{rc::Rc, sync::atomic::AtomicBool, time::Duration};

use gpui::{
    AnyElement, App, Context, Entity, Role, SharedString, Subscription, Window, div, prelude::*, px,
};
use leno_gpui_ui::{
    Autocomplete, ButtonKind, Combobox, Command, CommandDialog, Editor, Kbd, Listbox, NumberInput,
    OtpInput, PasswordInput, combobox,
    command::{self, Item},
    listbox::{self, Row},
    number_input::{self, Number},
    otp_input,
    primitives::async_options::{AsyncOptions, Options, Page},
    theme::{SPACE, TYPE},
    typography,
};

use super::{Gallery, field_width, samples};

pub struct Entry {
    password: Entity<Editor>,
    shown: bool,
    guests: Entity<number_input::Model>,
    budget: Entity<number_input::Model>,
    code: Entity<otp_input::Model>,
    language: listbox::Model,
    pub tags: Entity<combobox::Model>,
    pub found: Entity<AsyncOptions<(String, String), ()>>,
    spoken: Entity<combobox::Model>,
    pub palette: Entity<command::Model>,
    pub ran: SharedString,
    _shortcut: Subscription,
}

impl Entry {
    pub fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        let palette = cx.new(|cx| command::Model::new(window, cx));
        cx.subscribe(&palette, |s, _, event: &command::Event, cx| match event {
            command::Event::Run(key) => {
                let mut items = samples::COMMANDS.iter().flat_map(|(_, items)| *items);
                let name = items.find(|(k, ..)| k == key).map(|(_, name, ..)| *name);
                s.entry.ran = name.unwrap_or_default().into();
                cx.notify();
            }
            command::Event::Back => {}
        })
        .detach();
        let code = cx.new(|cx| otp_input::Model::new(window, cx));
        cx.observe(&code, |_, _, cx| cx.notify()).detach();
        let page = window.window_handle();
        let shortcut = cx.observe_keystrokes(move |s: &mut Gallery, event, window, cx| {
            let stroke = &event.keystroke;
            let mods = stroke.modifiers;
            let pressed =
                stroke.key == "k" && mods.number_of_modifiers() == 1 && mods.secondary(cx);
            if pressed && window.window_handle() == page {
                s.search(window, cx);
            }
        });
        let fails = Rc::new(AtomicBool::new(true));
        let found = cx.new(|cx| {
            AsyncOptions::new(Options::default(), cx, move |ask, cx| {
                // Stands in for a server.
                let wait = Duration::from_secs_f64(samples::TAG_SECONDS);
                let (timer, fails) = (cx.background_executor().timer(wait), fails.clone());
                async move {
                    timer.await;
                    let (items, has_more) = samples::find_tags(&ask.query, ask.page, &fails)?;
                    Ok(Page { items, has_more })
                }
            })
        });
        cx.observe(&found, |_, _, cx| cx.notify()).detach();
        let tags = cx.new(|cx| {
            let mut tags = combobox::Model::multiple(Vec::new(), window, cx);
            tags.set_source(&found);
            tags
        });
        // The names of the first choice, which nothing loaded yet.
        let known =
            samples::TAGS.map(|(key, label)| Row::Item(listbox::Item::new(key.into(), label)));
        combobox::Model::sync(&tags, &known, false, window, cx);
        tags.update(cx, |tags, cx| {
            tags.choose(vec!["design".into(), "docs".into()], cx);
        });
        Self {
            password: cx.new(|cx| Editor::new(samples::PASSWORD, window, cx)),
            shown: false,
            guests: cx.new(|cx| number_input::Model::new(Some(samples::GUESTS.0), window, cx)),
            budget: cx.new(|cx| number_input::Model::new(Some(samples::BUDGET.0), window, cx)),
            code,
            language: listbox::Model::single(Some("en".into()), cx),
            tags,
            found,
            spoken: cx.new(|cx| combobox::Model::free_text("", window, cx)),
            palette,
            ran: SharedString::default(),
            _shortcut: shortcut,
        }
    }

    pub fn dismiss(&self, window: &mut Window, cx: &mut App) {
        for list in [&self.tags, &self.spoken] {
            list.update(cx, |list, cx| list.close(window, cx));
        }
        self.palette
            .update(cx, |palette, cx| palette.close(window, cx));
    }
}

impl Gallery {
    /// Command-K or Ctrl-K opens the palette and closes it again.
    fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.slug != "command" || self.disabled {
            return;
        }
        self.entry.palette.update(cx, |palette, cx| {
            if palette.is_open() {
                palette.close(window, cx);
            } else {
                palette.open(window, cx);
            }
        });
    }
}

fn languages() -> [Row<'static, String>; 7] {
    samples::LANGUAGES.map(|(key, label, enabled)| {
        Row::Item(listbox::Item::new(key.into(), label).enabled(enabled))
    })
}

pub fn password_input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    PasswordInput::new("password", "Password")
        .description("Use at least 12 characters.")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.entry.password,
            s.entry.shown,
            cx.listener(|s, shown: &bool, _, cx| {
                s.entry.shown = *shown;
                cx.notify();
            }),
            window,
            cx,
        )
        .w(field_width(s, window))
        .into_any_element()
}

pub fn number_input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let (_, least, most) = samples::GUESTS;
    let guests = NumberInput::new("guests", "Guests")
        .number(Number::new().range(least, most))
        .disabled(s.disabled)
        .build(s.theme, &s.entry.guests, window, cx);
    let money = Number::new()
        .range(0., f64::INFINITY)
        .step(samples::BUDGET.1)
        .decimals(2)
        .grouped();
    let budget = NumberInput::new("budget", "Budget")
        .number(money)
        .disabled(s.disabled)
        .build(s.theme, &s.entry.budget, window, cx);
    div()
        .flex()
        .flex_col()
        .gap(px(SPACE.section))
        .w(field_width(s, window))
        .child(guests)
        .child(budget)
        .into_any_element()
}

pub fn otp_input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let help = if s.entry.code.read(cx).is_complete() {
        "Code complete"
    } else {
        "Enter the code from your email."
    };
    OtpInput::new("code", "Verification code")
        .length(samples::CODE_LENGTH)
        .split(3)
        .description(help)
        .disabled(s.disabled)
        .build(s.theme, &s.entry.code, window, cx)
        .into_any_element()
}

pub fn listbox(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let list = Listbox::new("language", "Language")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.entry.language,
            &languages(),
            cx.listener(|_, _: &[String], _, cx| cx.notify()),
            window,
            cx,
        );
    div().w(px(220.)).child(list).into_any_element()
}

pub fn combobox(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let found = s.entry.found.read(cx).state().items.clone();
    let found = found.iter();
    let tags: Vec<_> = found
        .map(|(key, name)| Row::Item(listbox::Item::new(key.clone(), name)))
        .collect();
    Combobox::new("tags", "Tags")
        .placeholder("Add tags")
        .clear("Clear tags")
        .description(samples::TAG_HINT)
        .loading("Loading tags")
        .failed("Could not load tags", "Try again")
        .results(|count| format!("{count} tags found").into())
        .empty("No tags found")
        .disabled(s.disabled)
        .build(s.theme, &s.entry.tags, &tags, window, cx)
        .w(field_width(s, window))
        .into_any_element()
}

pub fn autocomplete(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    Autocomplete::new("spoken", "Language")
        .placeholder("Start typing")
        .disabled(s.disabled)
        .build(s.theme, &s.entry.spoken, &languages(), window, cx)
        .w(field_width(s, window))
        .into_any_element()
}

pub fn command(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let groups = samples::COMMANDS.map(|(name, _)| name);
    let mut items = Vec::new();
    for (group, (_, commands)) in samples::COMMANDS.iter().enumerate() {
        for (key, name, words, keys) in *commands {
            let item = Item::new(*key, *name).keywords(*words).keys(keys);
            items.push(item.group(group));
        }
    }
    let palette = CommandDialog::new(Command::new("commands", "Commands").groups(&groups)).build(
        s.theme,
        &s.entry.palette,
        &items,
        window,
        cx,
    );
    let open = s
        .controls()
        .button_with_trailing_icon(
            "search-commands",
            "Search commands",
            ButtonKind::Outline,
            Kbd::new(s.theme, &["⌘", "K"]).build(),
            cx.listener(|s, _, window, cx| {
                s.entry
                    .palette
                    .update(cx, |palette, cx| palette.open(window, cx));
            }),
        )
        .debug_selector(|| "search-commands".into());
    let ran = s.entry.ran.clone();
    let ran = typography(div(), TYPE.body)
        .id("ran")
        .role(Role::Status)
        .aria_label(ran.clone())
        .text_color(s.theme.muted)
        .when(!ran.is_empty(), |el| el.pl(px(SPACE.group)))
        .child(ran);
    div()
        .flex()
        .items_center()
        .child(open)
        .child(ran)
        .child(palette)
        .into_any_element()
}
