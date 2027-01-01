//! The same GPUI views run in the test platform and the documentation iframe.
use std::time::Duration;

use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, Focusable, PathBuilder, Render, SharedString,
    Task, Window, canvas, div, point, prelude::*, px,
};
use leno_gpui_ui::{
    Accordion, Avatar, AvatarGroup, AvatarSize, Badge, BadgeKind, ButtonKind, ButtonSize,
    CheckboxGroup, Collapsible, ContextMenu, Controls, Density, Editor, Field, HoverCard, Input,
    InputEvent, Kbd, Menubar, Meter, Orientation, Panel, Popup, Progress, RadioGroup, Resizable,
    ScrollArea, SegmentedControl, Separator, Skeleton, Slider, Spinner, Status, Table, Textarea,
    Theme, Toast, Toaster, Toasts, ToggleGroup, Toolbar, Tooltip, Tree, accordion, calendar,
    dropdown::{Dropdown, Menu, Row, Selection},
    hover_card, menubar,
    primitives::Reason,
    resizable::{self, Pane},
    scroll_area,
    select::{Item, Model, Select},
    slider::{self, Steps},
    table,
    tabs::{TabVariant, Tabs},
    theme,
    theme::{SPACE, TYPE},
    toast::Kind,
    toggle, toolbar, tooltip, tree, typography,
};

#[cfg(target_family = "wasm")]
mod web;

mod dates;
use dates::{calendar, date_input, date_picker, time_input, wheel_picker};

mod entry;
use entry::{
    Entry, autocomplete, combobox, command, listbox, number_input, otp_input, password_input,
};
mod diagram;
mod journey;
mod moves;
mod plans;
mod values;
use diagram::Diagram;
use leno_gpui_ui as ui;
use moves::Moves;
use plans::Plans;

mod chats;
use chats::{Chats, composer, token_input, trigger_menu};
mod media;
use media::{Media, carousel, file_input, image_cropper};

#[path = "../../picture.rs"]
mod picture;
#[path = "../../uploads.rs"]
mod uploads;

mod map;
use map::drawer;

#[path = "../../moving.rs"]
mod moving;
#[path = "../../samples.rs"]
mod samples;
use samples::{FILE_TYPES, IconPosition, Options, ROLES, VIEWS};

type RenderDemo = fn(&Gallery, &mut Window, &mut Context<Gallery>) -> AnyElement;
const DEMOS: &[(&str, RenderDemo)] = &[
    ("button", button),
    ("button-group", button_group),
    ("checkbox", checkbox),
    ("switch", switch),
    ("radio", radio),
    ("tabs", tabs),
    ("select", select),
    ("dropdown", dropdown),
    ("slider", slider),
    ("input", input),
    ("textarea", textarea),
    ("field", field),
    ("progress", progress),
    ("toast", toast),
    ("popover", popover),
    ("tooltip", tooltip),
    ("dialog", dialog),
    ("alert-dialog", alert_dialog),
    ("separator", separator),
    ("badge", badge),
    ("kbd", kbd),
    ("spinner", spinner),
    ("skeleton", skeleton),
    ("avatar", avatar),
    ("meter", meter),
    ("collapsible", collapsible),
    ("accordion", accordion),
    ("toggle", toggle),
    ("segmented-control", segmented_control),
    ("scroll-area", scroll_area),
    ("password-input", password_input),
    ("number-input", number_input),
    ("otp-input", otp_input),
    ("listbox", listbox),
    ("combobox", combobox),
    ("autocomplete", autocomplete),
    ("command", command),
    ("hover-card", hover_card),
    ("drawer", drawer),
    ("context-menu", context_menu),
    ("menubar", menubar),
    ("toolbar", toolbar),
    ("resizable", resizable),
    ("tree", tree),
    ("table", table),
    ("composer", composer),
    ("trigger-menu", trigger_menu),
    ("token-input", token_input),
    ("file-input", file_input),
    ("image-cropper", image_cropper),
    ("carousel", carousel),
    ("calendar", calendar),
    ("date-picker", date_picker),
    ("date-input", date_input),
    ("time-input", time_input),
    ("wheel-picker", wheel_picker),
    ("week-view", plans::week_view),
    ("board", plans::board),
    ("sortable", moves::sortable),
    ("swipe-actions", moves::swipe_actions),
    ("canvas", diagram::canvas),
    ("rating", values::rating),
    ("color-picker", values::color_picker),
    ("editable", values::editable),
    ("pagination", journey::pagination),
    ("stepper", journey::stepper),
    ("timeline", journey::timeline),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Draft {
    Editing,
    Discarded,
}

pub struct Gallery {
    #[cfg(target_family = "wasm")]
    boundary: gpui::FocusHandle,
    render_demo: RenderDemo,
    slug: &'static str,
    theme: Theme,
    disabled: bool,
    options: Options,
    history: u8,
    file_types: CheckboxGroup<&'static str>,
    active: bool,
    choice: SharedString,
    field: Model,
    menu: Dropdown,
    popup: Popup,
    hint: tooltip::Model,
    toasts: Toasts,
    saving: Option<Task<()>>,
    step: usize,
    volume: slider::Model,
    price: slider::Model,
    questions: accordion::Model,
    formats: toggle::Model,
    cities: scroll_area::Model,
    name: Entity<Editor>,
    comment: Entity<Editor>,
    entry: Entry,
    dates: dates::Dates,
    map: map::Map,
    journey: journey::Journey,
    values: values::Values,
    card: hover_card::Model,
    clip: Dropdown,
    menus: menubar::Model,
    /// Whether the sidebar and the status bar show.
    shown: [bool; 2],
    ran: SharedString,
    panes: resizable::Model,
    files: tree::Model,
    paths: Vec<tree::Item>,
    invoices: table::Model,
    chats: Chats,
    media: Media,
    /// Moves the uploads on.
    uploading: Option<Task<()>>,
    plans: Plans,
    moves: Moves,
    diagram: Diagram,
    confirmed: bool,
    draft: Draft,
}

/// The name and the comment, which say so when they are sent.
fn editors(window: &mut Window, cx: &mut Context<Gallery>) -> [Entity<Editor>; 2] {
    let name = cx.new(|cx| Editor::new("", window, cx));
    cx.subscribe(&name, |this, editor, event: &InputEvent, cx| {
        match event {
            InputEvent::Submit => this.confirmed = !editor.read(cx).text().trim().is_empty(),
            InputEvent::Change => this.confirmed = false,
            InputEvent::Focus(_) => return,
        }
        cx.notify();
    })
    .detach();
    let comment = cx.new(|cx| Editor::multiline("", window, cx));
    cx.subscribe_in(
        &comment,
        window,
        |this, editor, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Submit if !editor.read(cx).text().trim().is_empty() => {
                    editor.update(cx, |editor, cx| editor.set_text("", window, cx));
                    this.confirmed = true;
                }
                InputEvent::Change if !editor.read(cx).text().is_empty() => {
                    this.confirmed = false;
                }
                InputEvent::Submit | InputEvent::Change | InputEvent::Focus(_) => return,
            }
            cx.notify();
        },
    )
    .detach();
    [name, comment]
}

impl Gallery {
    pub fn new(slug: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let &(slug, render_demo) = DEMOS
            .iter()
            .find(|(key, _)| *key == slug)
            .unwrap_or(&DEMOS[0]);
        let [name, comment] = editors(window, cx);
        let popup = match slug {
            "dialog" => Popup::dialog("details", cx),
            "alert-dialog" => Popup::alert_dialog("discard", cx),
            "drawer" => Popup::dialog("filters", cx),
            _ => Popup::popover("guide", cx),
        };
        let choice = match slug {
            "select" => ROLES[0],
            "tabs" => "profile",
            "segmented-control" => "week",
            "field" => "",
            _ => "System",
        }
        .into();
        let mut questions = accordion::Model::single();
        questions.on(&samples::QUESTIONS[0].0.into(), accordion::Input::Open);
        let rows = VIEWS
            .iter()
            .enumerate()
            .map(|(i, name)| Row::radio(*name, i == 0).close_on_click(true))
            .collect();
        Self {
            #[cfg(target_family = "wasm")]
            boundary: cx.focus_handle().tab_stop(true).tab_index(-1),
            render_demo,
            slug,
            theme: theme(false),
            disabled: false,
            options: Options::default(),
            history: 1,
            file_types: CheckboxGroup::default(),
            active: slug != "toggle",
            choice,
            field: Model::new("role", cx),
            menu: Dropdown::new("view", rows, cx).controlled(true),
            popup,
            hint: tooltip::Model::new("hint", cx),
            toasts: Toasts::new(cx),
            saving: None,
            step: 0,
            volume: slider::Model::new("volume", Steps::new(0., 100., 5.), [40.], cx),
            price: slider::Model::new("price", Steps::new(0., 500., 10.), [100., 300.], cx),
            questions,
            formats: toggle::Model::multiple(vec!["bold".into()]),
            cities: scroll_area::Model::new("cities", cx),
            name,
            comment,
            entry: Entry::new(window, cx),
            dates: dates::Dates::new(window, cx),
            map: map::Map::new(cx),
            journey: journey::Journey::default(),
            values: values::Values::new(window, cx),
            card: hover_card::Model::new("card", cx),
            clip: Dropdown::new("clip", samples::CLIP_ACTIONS.map(Row::item).into(), cx),
            menus: menubar::Model::new("menus"),
            shown: [true, false],
            ran: SharedString::default(),
            panes: resizable::Model::new("panes"),
            files: tree::Model::new(cx).opened(["src"]).selected("src/main.rs"),
            paths: tree::tree_from_paths(&samples::PATHS),
            invoices: table::Model::new(cx),
            chats: Chats::new(window, cx),
            media: Media::new(cx),
            uploading: None,
            plans: Plans::new(cx),
            moves: Moves::new(cx),
            diagram: Diagram::new(window, cx),
            confirmed: false,
            draft: Draft::Editing,
        }
    }

    pub fn configure(
        &mut self,
        slug: &str,
        settings: Settings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.slug != slug || settings.reset || settings.disabled {
            if self.popup.is_open() {
                self.popup.close(window, cx);
            }
            if self.map.places.is_open() {
                self.map.places.close(window, cx);
            }
            self.dates.close(window, cx);
            self.field.close();
            self.menu.close();
            self.clip.close();
            self.menus.close();
            self.card.close(Reason::Disabled, window, cx);
            self.entry.dismiss(window, cx);
            self.chats.dismiss(window, cx);
            self.hint.close(Reason::Disabled, window, cx);
        }
        if self.slug != slug || settings.reset {
            *self = Self::new(slug, window, cx);
        }
        self.disabled = settings.disabled;
        self.dates.set_disabled(settings.disabled, cx);
        self.volume.set_disabled(settings.disabled);
        self.price.set_disabled(settings.disabled);
        let options = Options::from_bits(settings.options);
        if options != self.options {
            self.media.follow(options, cx);
            self.options = options;
        }
        self.theme = settings.theme;
        self.run_uploads(cx);
        cx.notify();
    }

    fn save(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let id = self.toasts.loading(Toast::new("Saving changes"), cx);
        let delay = Duration::from_secs_f64(samples::SAVE_SECONDS);
        let timer = cx.background_executor().timer(delay);
        self.saving = Some(cx.spawn(async move |this, cx| {
            timer.await;
            // The gallery is gone once its window closes.
            let _ = this.update(cx, |s, cx| {
                let saved = Toast::new("Changes saved")
                    .description(samples::SAVED)
                    .kind(Kind::Success);
                s.toasts.settle(&id, saved, cx);
                s.saving = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn controls(&self) -> Controls {
        Controls::new(self.theme).disabled(self.disabled)
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub theme: Theme,
    pub disabled: bool,
    pub reset: bool,
    pub options: u32,
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .bg(self.theme.bg)
            .text_color(self.theme.ink)
            .text_size(px(14.))
            .flex()
            .items_center()
            .justify_center();
        #[cfg(target_family = "wasm")]
        let root = {
            // GPUI cycles through one tab order. A stop before the first control
            // marks both ends of that cycle for the embedding document.
            root.font_family("Inter").child(
                div()
                    .id("boundary")
                    .absolute()
                    .size_0()
                    .track_focus(&self.boundary),
            )
        };
        #[cfg(target_family = "wasm")]
        let root = web::with_file_dialog(root, cx);
        root.on_key_down(|event, window, cx| {
            if event.keystroke.key == "tab" {
                if event.keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                cx.stop_propagation();
            }
        })
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .child((self.render_demo)(self, window, cx)),
        )
        .child(
            Toaster::new(self.theme)
                .on_action(cx.listener(|s, id: &str, _, cx| {
                    s.moves.mail.undo(id);
                    s.toasts.close(id, cx);
                    cx.notify();
                }))
                .build(&self.toasts, window, cx),
        )
    }
}

pub fn button(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let kind = s.options.kind;
    let ink = kind.ink(s.theme);
    let d = s.options.size.metrics(&s.theme);
    let loading = s.options.loading && !s.disabled;
    let controls = s.controls().button_size(s.options.size);
    let controls = if loading {
        controls.status(Status::Busy)
    } else {
        controls
    };
    let plus = || {
        let line = px(d.icon * 0.75);
        div()
            .size(px(d.icon - 2.))
            .flex()
            .items_center()
            .justify_center()
            .child(div().w(line).h(px(1.5)).bg(ink))
            .child(div().absolute().w(px(1.5)).h(line).bg(ink))
    };
    let proceed = cx.listener(|s, _, _, cx| {
        s.confirmed = true;
        cx.notify();
    });
    match s.options.icon {
        IconPosition::None => controls.button("continue", "Continue", kind, proceed),
        IconPosition::Start => {
            controls.button_with_icon("continue", "Continue", kind, plus(), proceed)
        }
        IconPosition::End => {
            controls.button_with_trailing_icon("continue", "Continue", kind, plus(), proceed)
        }
    }
    .into_any_element()
}

pub fn button_group(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let controls = s.controls();
    let undo = controls.disabled(s.disabled || s.history == 0).button(
        "undo",
        "Undo",
        ButtonKind::Outline,
        cx.listener(|s, _, _, cx| {
            s.history = s.history.saturating_sub(1);
            cx.notify();
        }),
    );
    let redo = controls.disabled(s.disabled || s.history == 2).button(
        "redo",
        "Redo",
        ButtonKind::Outline,
        cx.listener(|s, _, _, cx| {
            s.history = (s.history + 1).min(2);
            cx.notify();
        }),
    );
    controls
        .button_group("history", "Edit history", [undo, redo])
        .into_any_element()
}

pub fn checkbox(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let controls = s.controls();
    let all = controls.checkbox(
        "all",
        "Select all",
        s.file_types.parent(&FILE_TYPES),
        cx.listener(|s, _, _, cx| {
            s.file_types.press_parent(&FILE_TYPES, &[]);
            cx.notify();
        }),
    );
    let items = FILE_TYPES.map(|name| {
        controls.checkbox(
            name,
            name,
            s.file_types.is_checked(&name),
            cx.listener(move |s, _, _, cx| {
                s.file_types.press(&name);
                cx.notify();
            }),
        )
    });
    div()
        .id("file_types")
        .role(gpui::Role::Group)
        .aria_label("File types")
        .flex()
        .flex_col()
        .items_start()
        .gap(px(SPACE.stack))
        .child(all)
        .child(
            div()
                .pl(px(s.theme.sizes().choice.mark + SPACE.inline))
                .flex()
                .flex_col()
                .gap(px(SPACE.stack))
                .children(items),
        )
        .into_any_element()
}

pub fn switch(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    s.controls()
        .switch(
            "autosave",
            "Auto-save",
            s.active,
            cx.listener(|s, on: &bool, _, cx| {
                s.active = *on;
                cx.notify();
            }),
        )
        .into_any_element()
}

pub fn radio(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    RadioGroup::new("appearance", "Appearance")
        .option("System", "System")
        .option("Light", "Light")
        .option("Dark", "Dark")
        .disabled(s.disabled)
        .build(
            s.theme,
            &s.choice,
            cx.listener(|s, key: &SharedString, _, cx| {
                s.choice = key.clone();
                cx.notify();
            }),
        )
        .into_any_element()
}

fn view_icon(name: &str, ink: gpui::Hsla) -> gpui::Div {
    div()
        .relative()
        .size(px(16.))
        .flex_none()
        .children(samples::view_icon(name).iter().map(|&[x, y, w, h]| {
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w))
                .h(px(h))
                .bg(ink)
        }))
}

pub fn tabs(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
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
            &s.choice,
            |key| {
                let description = samples::description(key);
                typography(div(), TYPE.body)
                    .flex()
                    .justify_center()
                    .items_center()
                    .text_color(s.theme.muted)
                    .child(description)
            },
            cx.listener(|s, key: &SharedString, _, cx| {
                s.choice = key.clone();
                cx.notify();
            }),
        )
        .w(px(if s.theme.density == Density::Compact {
            232.
        } else {
            248.
        }))
        .into_any_element()
}

pub fn select(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let items = ROLES.map(|label| Item::new(label, label));
    Select::new(s.theme, "Role")
        .disabled(s.disabled)
        .build(
            &s.field,
            &items,
            Some(&s.choice),
            cx.listener(|s, key: &SharedString, _, cx| {
                s.choice = key.clone();
                cx.notify();
            }),
            window,
            cx,
        )
        .into_any_element()
}

pub fn dropdown(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let rows = s.menu.rows();
    let value = rows
        .iter()
        .find(|row| row.checked)
        .map_or(VIEWS[0], |row| row.label.as_str());
    let ink = s.theme.ink;
    Menu::new(s.theme, "View")
        .value(value.to_owned())
        .leading(move |label| view_icon(label, ink))
        .disabled(s.disabled)
        .build(
            &s.menu,
            cx.listener(|s, selection: &Selection, _, cx| {
                s.menu.accept(&selection.path);
                cx.notify();
            }),
            window,
            cx,
        )
        .into_any_element()
}

pub fn input(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    Input::new("name", "Project name")
        .placeholder("e.g. Website redesign")
        .clear("clear", "Clear name")
        .disabled(s.disabled)
        .status(if s.confirmed { "Confirmed" } else { "" })
        .build(s.theme, &s.name, window, cx)
        .w(field_width(s, window))
        .into_any_element()
}

fn field_width(s: &Gallery, window: &Window) -> gpui::Pixels {
    let width = match s.theme.density {
        Density::Compact => 208.,
        Density::Regular => 248.,
    };
    (window.viewport_size().width - px(16.)).clamp(px(1.), px(width))
}

pub fn textarea(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    Textarea::new("comment", "Comment")
        .placeholder("What should change?")
        .description("Visible to everyone on the project")
        .status(if s.confirmed { "Posted" } else { "" })
        .disabled(s.disabled)
        .build(s.theme, &s.comment, window, cx)
        .w(field_width(s, window))
        .into_any_element()
}

pub fn field(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let missing = s.confirmed && s.choice.is_empty();
    let error = if missing {
        "Choose a role to continue"
    } else {
        ""
    };
    let width = field_width(s, window);
    let items = ROLES.map(|label| Item::new(label, label));
    let select = Select::new(s.theme, "Role")
        .placeholder("Choose a role")
        .error(error)
        .disabled(s.disabled)
        .width(width.into())
        .build(
            &s.field,
            &items,
            Some(&s.choice),
            cx.listener(|s, key: &SharedString, _, cx| {
                s.choice = key.clone();
                cx.notify();
            }),
            window,
            cx,
        );
    let role = Field::new("access", "Role")
        .required(true)
        .description("Controls who can edit")
        .error(error)
        .disabled(s.disabled)
        .focus(s.field.focus_handle(cx))
        .build(s.theme, select);
    let submit = s.controls().button(
        "invite",
        "Send invite",
        ButtonKind::Primary,
        cx.listener(|s, _, window, cx| {
            s.confirmed = true;
            if s.choice.is_empty() {
                s.field.focus_handle(cx).focus(window, cx);
            }
            cx.notify();
        }),
    );
    div()
        .flex()
        .flex_col()
        .items_start()
        .w(width)
        .gap(px(SPACE.group))
        .child(role)
        .child(submit)
        .into_any_element()
}

pub fn slider(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let heading = |name: &'static str, value: String| {
        typography(div(), TYPE.body)
            .flex()
            .justify_between()
            .child(typography(div(), TYPE.body_strong).child(name))
            .child(div().text_color(s.theme.muted).child(value))
    };
    let range = s.price.values().into_iter().map(samples::price);
    let range = range.collect::<Vec<_>>().join(" – ");
    let level = Slider::new(s.theme, "Volume")
        .value_text(samples::percent)
        .on_change(cx.listener(|_, _: &[f32], _, cx| cx.notify()))
        .build(&s.volume, window, cx);
    let limits = Slider::new(s.theme, "Price")
        .thumbs(["Minimum", "Maximum"])
        .value_text(samples::price)
        .on_change(cx.listener(|_, _: &[f32], _, cx| cx.notify()))
        .build(&s.price, window, cx);
    div()
        .flex()
        .flex_col()
        .w(field_width(s, window))
        .gap(px(SPACE.group))
        .child(heading("Volume", samples::percent(s.volume.value())))
        .child(level)
        .child(heading("Price", range))
        .child(limits)
        .into_any_element()
}

pub fn progress(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let bar = Progress::new(s.theme, "Uploading photos", samples::UPLOADED[s.step])
        .label(true)
        .build("upload", window, cx);
    let advance = s.controls().button(
        "advance",
        "Advance",
        ButtonKind::Outline,
        cx.listener(|s, _, _, cx| {
            s.step = (s.step + 1) % samples::UPLOADED.len();
            cx.notify();
        }),
    );
    div()
        .flex()
        .flex_col()
        .items_start()
        .w(field_width(s, window))
        .gap(px(SPACE.card))
        .child(bar)
        .child(advance)
        .into_any_element()
}

pub fn toast(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let controls = s.controls();
    let archive = controls.button(
        "archive",
        "Archive",
        ButtonKind::Outline,
        cx.listener(|s, _, _, cx| {
            let archived = Toast::new("Project archived")
                .description(samples::ARCHIVED)
                .kind(Kind::Success)
                .timeout(10.)
                .action("Undo");
            s.toasts.add(archived, cx);
        }),
    );
    let save = controls.disabled(s.disabled || s.saving.is_some()).button(
        "save",
        "Save",
        ButtonKind::Outline,
        cx.listener(Gallery::save),
    );
    div()
        .flex()
        .gap(px(SPACE.stack))
        .child(archive)
        .child(save)
        .into_any_element()
}

pub fn popover(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    Panel::new(
        s.theme,
        "Sharing options",
        "Link access",
        samples::GUIDE,
        "Got it",
    )
    .disabled(s.disabled)
    .build(&s.popup, window, cx)
    .into_any_element()
}

pub fn tooltip(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let controls = s.controls();
    let mut toolbar = div().flex().gap(px(SPACE.stack));
    for (key, name, text, shortcut) in samples::STYLES {
        let button = controls.button(
            key,
            name,
            ButtonKind::Outline,
            cx.listener(|_, _, _, cx| cx.notify()),
        );
        toolbar = toolbar.child(
            Tooltip::new(s.theme, key, text)
                .shortcut(shortcut)
                .build(button, &s.hint, window, cx),
        );
    }
    toolbar.into_any_element()
}

pub fn dialog(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    Panel::new(
        s.theme,
        "File details",
        "Project brief.pdf",
        samples::DETAILS,
        "Done",
    )
    .disabled(s.disabled)
    .build(&s.popup, window, cx)
    .into_any_element()
}

pub fn alert_dialog(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    if s.draft == Draft::Discarded {
        return s
            .controls()
            .button(
                "restore",
                "Restore draft",
                ButtonKind::Outline,
                cx.listener(|s, _, _, cx| {
                    s.draft = Draft::Editing;
                    cx.notify();
                }),
            )
            .track_focus(s.popup.trigger_focus())
            .into_any_element();
    }
    Panel::new(
        s.theme,
        "Discard draft",
        "Discard this draft?",
        samples::DISCARD,
        "Cancel",
    )
    .disabled(s.disabled)
    .confirm(
        "Discard",
        cx.listener(|s, _, _, cx| {
            s.draft = Draft::Discarded;
            cx.notify();
        }),
    )
    .build(&s.popup, window, cx)
    .into_any_element()
}

pub fn separator(s: &Gallery, window: &mut Window, _: &mut Context<Gallery>) -> AnyElement {
    let (title, text) = samples::SEPARATOR;
    let mut links = div().flex().gap(px(SPACE.card));
    for (at, link) in samples::LINKS.into_iter().enumerate() {
        links = links
            .when(at > 0, |row| {
                row.child(Separator::vertical(s.theme).build().id(("line", at)))
            })
            .child(typography(div(), TYPE.input).child(link));
    }
    div()
        .flex()
        .flex_col()
        .w(field_width(s, window))
        .gap(px(SPACE.card))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(SPACE.tight))
                .child(typography(div(), TYPE.action).child(title))
                .child(
                    typography(div(), TYPE.input)
                        .text_color(s.theme.muted)
                        .child(text),
                ),
        )
        .child(Separator::horizontal(s.theme).build())
        .child(links)
        .into_any_element()
}

fn check_icon(ink: gpui::Hsla) -> impl IntoElement {
    let paint = move |bounds: gpui::Bounds<gpui::Pixels>, (), window: &mut Window, _: &mut App| {
        let at = |x, y| bounds.origin + point(bounds.size.width * x, bounds.size.height * y);
        let mut path = PathBuilder::stroke(px(1.25));
        path.move_to(at(0.16, 0.56));
        path.line_to(at(0.38, 0.78));
        path.line_to(at(0.84, 0.28));
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    };
    canvas(|_, _, _| (), paint).size_full()
}

pub fn badge(s: &Gallery, window: &mut Window, _: &mut Context<Gallery>) -> AnyElement {
    let kinds = [
        BadgeKind::Primary,
        BadgeKind::Secondary,
        BadgeKind::Outline,
        BadgeKind::Info,
        BadgeKind::Success,
        BadgeKind::Warning,
        BadgeKind::Danger,
    ];
    let badges = kinds.into_iter().zip(samples::BADGES).map(|(kind, text)| {
        let badge = Badge::new(s.theme, text).kind(kind);
        if kind == BadgeKind::Success {
            badge.icon(check_icon(kind.colors(&s.theme).ink)).build()
        } else {
            badge.build()
        }
    });
    div()
        .flex()
        .flex_wrap()
        .justify_center()
        .w(field_width(s, window))
        .gap(px(SPACE.stack))
        .children(badges)
        .into_any_element()
}

pub fn kbd(s: &Gallery, _: &mut Window, _: &mut Context<Gallery>) -> AnyElement {
    let rows = samples::SHORTCUTS.map(|(name, keys)| {
        typography(div(), TYPE.input)
            .flex()
            .items_center()
            .justify_between()
            .child(name)
            .child(Kbd::new(s.theme, keys).build())
    });
    div()
        .flex()
        .flex_col()
        .w(px(240.))
        .gap(px(SPACE.group))
        .children(rows)
        .into_any_element()
}

pub fn spinner(s: &Gallery, _: &mut Window, _: &mut Context<Gallery>) -> AnyElement {
    let loading = Spinner::new(s.theme)
        .label(samples::LOADING)
        .build("loading");
    div()
        .flex()
        .items_center()
        .gap(px(SPACE.section))
        .child(
            typography(div(), TYPE.input)
                .flex()
                .items_center()
                .gap(px(SPACE.stack))
                .child(loading)
                .child(samples::LOADING),
        )
        .child(Spinner::new(s.theme).size(24.).build("large"))
        .into_any_element()
}

pub fn skeleton(s: &Gallery, _: &mut Window, _: &mut Context<Gallery>) -> AnyElement {
    let lines = Skeleton::text(s.theme, 2).build("lines");
    div()
        .flex()
        .flex_col()
        .w(px(260.))
        .gap(px(SPACE.card))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE.group))
                .child(Skeleton::circle(s.theme, 40.).build("circle"))
                .child(div().flex_1().min_w_0().child(lines)),
        )
        .child(Skeleton::block(s.theme, 96.).build("block"))
        .into_any_element()
}

pub fn avatar(s: &Gallery, _: &mut Window, _: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let sizes = [AvatarSize::Sm, AvatarSize::Md, AvatarSize::Lg];
    let singles = sizes.into_iter().zip(samples::PEOPLE).map(|(size, name)| {
        let avatar = Avatar::new(t, name).size(size);
        if size == AvatarSize::Md {
            avatar.badge(t.success, "Online").build()
        } else {
            avatar.build()
        }
    });
    let people = samples::PEOPLE.map(|name| Avatar::new(t, name));
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(SPACE.section))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SPACE.group))
                .children(singles),
        )
        .child(
            AvatarGroup::new(t, "Members")
                .max(3)
                .build(people)
                .self_center(),
        )
        .into_any_element()
}

pub fn meter(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let storage = Meter::new(s.theme, "Storage", samples::STORAGE)
        .range(0., 512.)
        .label(true)
        .format(samples::storage_text)
        .build("storage", window, cx);
    let battery = Meter::new(s.theme, "Battery", 18.)
        .label(true)
        .style_bar(|bar| bar.bg(s.theme.warning))
        .build("battery", window, cx);
    div()
        .flex()
        .flex_col()
        .w(field_width(s, window))
        .gap(px(SPACE.section))
        .child(storage)
        .child(battery)
        .into_any_element()
}

fn answer(s: &Gallery, text: &'static str) -> gpui::Div {
    div().text_color(s.theme.muted).child(text)
}

/// Keep the first row still while a panel below it opens.
fn stage(s: &Gallery, window: &Window, content: impl IntoElement) -> AnyElement {
    div()
        .w(field_width(s, window))
        .h(px(224.))
        .child(content)
        .into_any_element()
}

pub fn collapsible(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let (title, text) = samples::RECOVERY;
    let codes = Collapsible::new(s.theme, title, s.active)
        .disabled(s.disabled)
        .build(
            "recovery",
            answer(s, text),
            cx.listener(|s, open: &bool, _, cx| {
                s.active = *open;
                cx.notify();
            }),
            window,
            cx,
        );
    stage(s, window, codes)
}

pub fn accordion(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let mut list = Accordion::new(s.theme);
    for (key, title, text) in samples::QUESTIONS {
        list = list.item_enabled(key, title, answer(s, text), !s.disabled);
    }
    let questions = list.build(
        "questions",
        &s.questions,
        cx.listener(|s, key: &str, _, cx| {
            s.questions.on(&key.to_owned(), accordion::Input::Toggle);
            cx.notify();
        }),
        window,
        cx,
    );
    stage(s, window, questions)
}

pub fn toggle(s: &Gallery, _: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let mute = s.controls().toggle(
        "mute",
        "Mute",
        s.active,
        cx.listener(|s, on: &bool, _, cx| {
            s.active = *on;
            cx.notify();
        }),
    );
    let mut formats = ToggleGroup::new(s.theme, "formats", "Text format").disabled(s.disabled);
    for (key, label) in samples::FORMATS {
        formats = formats.item(key, label);
    }
    let formats = formats.build(
        &s.formats,
        cx.listener(|s, key: &str, _, cx| {
            s.formats.on(toggle::Input::Press(key.to_owned()));
            cx.notify();
        }),
    );
    div()
        .flex()
        .items_center()
        .gap(px(SPACE.section))
        .child(mute)
        .child(formats)
        .into_any_element()
}

pub fn segmented_control(
    s: &Gallery,
    window: &mut Window,
    cx: &mut Context<Gallery>,
) -> AnyElement {
    let mut ranges = SegmentedControl::new(s.theme, "range", "Range").disabled(s.disabled);
    for (key, label) in samples::RANGES {
        ranges = ranges.option(key, label);
    }
    let ranges = ranges.build(
        &s.choice,
        cx.listener(|s, key: &str, _, cx| {
            s.choice = key.to_owned().into();
            cx.notify();
        }),
    );
    div()
        .w(field_width(s, window))
        .child(ranges)
        .into_any_element()
}

pub fn scroll_area(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let cities = typography(div(), TYPE.input)
        .flex()
        .flex_col()
        .p(px(SPACE.group))
        .gap(px(SPACE.stack))
        .children(samples::CITIES);
    let area = ScrollArea::new(t)
        .label("Cities")
        .fade_into(t.surface)
        .radius(t.radii.lg - 1.)
        .build(&s.cities, cities, window, cx);
    div()
        .w(px(220.))
        .h(px(180.))
        .rounded(px(t.radii.lg))
        .border_1()
        .border_color(t.border)
        .bg(t.surface)
        .child(area)
        .into_any_element()
}

pub fn hover_card(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let (name, role, place) = samples::PROFILE;
    let link = s
        .controls()
        .button("profile", name, ButtonKind::Link, |_, _, _| {});
    let detail = |text| typography(div(), TYPE.body).child(text);
    let card = div()
        .flex()
        .items_center()
        .gap(px(SPACE.group))
        .child(Avatar::new(s.theme, name).size(AvatarSize::Lg).build())
        .child(
            div()
                .flex()
                .flex_col()
                .child(typography(div(), TYPE.body_strong).child(name))
                .child(detail(role))
                .child(detail(place).text_color(s.theme.muted)),
        );
    HoverCard::new(s.theme, "profile", name)
        .disabled(s.disabled)
        .build(link, card, &s.card, window, cx)
        .into_any_element()
}

pub fn context_menu(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let area = typography(div(), TYPE.body)
        .id("clip")
        .debug_selector(|| "clip".into())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .w(px(260.))
        .h(px(140.))
        .rounded(px(t.radii.lg))
        .border_1()
        .border_color(t.border)
        .text_color(t.muted)
        .child("Right-click here")
        .when(!s.ran.is_empty(), |el| {
            el.child(div().text_color(t.ink).child(s.ran.clone()))
        });
    let [cut, copy, paste, delete] = samples::CLIP_ACTIONS;
    ContextMenu::new(t, "Clip")
        .disabled(s.disabled)
        .radius(t.radii.lg)
        .shortcut(cut, "⌘X")
        .shortcut(copy, "⌘C")
        .shortcut(paste, "⌘V")
        .shortcut(delete, "⌫")
        .danger(delete)
        .build(
            area,
            &s.clip,
            cx.listener(|s, chosen: &Selection, _, cx| {
                let action = chosen.path.first();
                let action = action.and_then(|&at| samples::CLIP_ACTIONS.get(at));
                s.ran = action.copied().unwrap_or_default().into();
                cx.notify();
            }),
            window,
            cx,
        )
        .into_any_element()
}

pub fn menubar(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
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
    let [sidebar, status] = s.shown;
    let view = vec![
        Row::checkbox("Sidebar", sidebar),
        Row::checkbox("Status bar", status),
    ];
    Menubar::new(s.theme, "menus", "Editor")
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
            &s.menus,
            cx.listener(|s, chosen: &menubar::Selection, _, cx| {
                let at = chosen.path.first().filter(|_| chosen.menu == 2);
                if let Some(shown) = at.and_then(|&at| s.shown.get_mut(at)) {
                    *shown = !*shown;
                    cx.notify();
                }
            }),
            window,
            cx,
        )
        .into_any_element()
}

pub fn toolbar(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let formats = samples::FORMATS.map(|(key, label)| {
        let pressed = s.formats.value().iter().any(|format| format == key);
        toolbar::Item::toggle(
            key,
            label,
            pressed,
            cx.listener(move |s, _: &bool, _, cx| {
                s.formats.on(toggle::Input::Press(key.to_owned()));
                cx.notify();
            }),
        )
    });
    let travel = |to| {
        cx.listener(move |s: &mut Gallery, _: &ClickEvent, _, cx| {
            s.history = to;
            cx.notify();
        })
    };
    let undo = toolbar::Item::button("undo", "Undo", travel(0)).enabled(s.history == 1);
    let redo = toolbar::Item::button("redo", "Redo", travel(1)).enabled(s.history == 0);
    let share = toolbar::Item::button("share", "Share", |_, _, _| {}).kind(ButtonKind::Outline);
    Toolbar::new(s.theme, "format", "Formatting")
        .disabled(s.disabled)
        .group("Text format", formats)
        .separator()
        .item(undo)
        .item(redo)
        .separator()
        .item(share)
        .build(window, cx)
        .into_any_element()
}

/// Keep a wide demo inside a narrow canvas.
fn wide(width: f32, window: &Window) -> gpui::Pixels {
    (window.viewport_size().width - px(SPACE.card)).clamp(px(1.), px(width))
}

pub fn resizable(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let t = s.theme;
    let pane = |(title, text): (&'static str, &'static str)| {
        typography(div(), TYPE.body)
            .p(px(SPACE.group))
            .child(typography(div(), TYPE.body_strong).child(title))
            .child(div().text_color(t.muted).child(text))
    };
    let [files, preview] = samples::PANES;
    let panes = Resizable::new(t, "panes", "Project")
        .grip(true)
        .disabled(s.disabled)
        .pane(files.0, Pane::new(0.25).min(90.).collapsible(), pane(files))
        .pane(preview.0, Pane::new(0.75), pane(preview))
        .build(&s.panes, window, cx);
    div()
        .w(wide(360., window))
        .h(px(200.))
        .rounded(px(t.radii.lg))
        .border_1()
        .border_color(t.border)
        .bg(t.surface)
        .child(panes)
        .into_any_element()
}

pub fn tree(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let on_move = tree::Handler::new(cx.listener(|s, moved: &tree::Moved, _, cx| {
        s.paths.clone_from(&moved.items);
        cx.notify();
    }));
    let files = Tree::new(s.theme, "files", "Files")
        .icon(tree::files)
        .reorder(on_move)
        .disabled(s.disabled)
        .build(&s.paths, &s.files, |_, _, _| {}, window, cx);
    div().w(px(240.)).child(files).into_any_element()
}

pub fn table(s: &Gallery, window: &mut Window, cx: &mut Context<Gallery>) -> AnyElement {
    let mut rows = samples::INVOICES;
    let sort = s.invoices.sort();
    if let Some(column) = sort.column() {
        rows.sort_by(|a, b| {
            sort.apply(match column.as_ref() {
                "Invoice" => a.0.cmp(b.0),
                "Customer" => a.1.cmp(b.1),
                _ => a.2.cmp(&b.2),
            })
        });
    }
    let [invoice, customer, amount] = samples::COLUMNS;
    let invoices = Table::new(s.theme, "invoices", "Invoices")
        .column(invoice, invoice)
        .column(customer, customer)
        .column_end(amount, amount)
        .share(customer, 1.2)
        .sortable(&samples::COLUMNS)
        .selection(table::Selection::Cell)
        .disabled(s.disabled)
        .build(
            rows.len(),
            &s.invoices,
            move |cell| {
                let Some((invoice, customer, amount)) = rows.get(cell.row).copied() else {
                    return SharedString::default();
                };
                match cell.col {
                    0 => invoice.into(),
                    1 => customer.into(),
                    _ => samples::amount(amount).into(),
                }
            },
            window,
            cx,
        );
    div()
        .w(wide(400., window))
        .child(invoices)
        .into_any_element()
}

#[cfg(test)]
mod tests;
