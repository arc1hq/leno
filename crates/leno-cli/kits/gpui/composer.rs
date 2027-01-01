// SPDX-License-Identifier: MIT-0

//! The box people write a message in, for chats, comments and prompts. Store a
//! [`Model`] in the view. The app keeps the files and the messages.

use gpui::{
    AnyElement, App, Div, Focusable, MouseButton, SharedString, Stateful, StyleRefinement, Window,
    div, prelude::*, px,
};
pub use leno_gpui::composer::Composer as Model;
use leno_gpui::composer::{Options, Shown};

use super::{
    button::{ButtonKind, overlay},
    controls::{ButtonSize, Controls},
    field::Field,
    field_box::Surface,
    file_input::{
        Chosen, FileItem, Files, Fit, Rules, file_options, list, verdict, verdict_colors,
    },
    icons,
    style::{Theme, restyle, typography},
    textarea::text,
    theme::{DISABLED, Density, SPACE},
    token_input::{self, Token, TokenText, face},
};

type Choose = Box<dyn Fn(&Chosen, &mut Window, &mut App)>;
type Stop = Box<dyn Fn(&mut Window, &mut App)>;

/// A text field that grows with its text, with files above it and buttons below.
#[must_use]
pub struct Composer {
    field: Field,
    box_style: StyleRefinement,
    hint: SharedString,
    rows: Option<u16>,
    enter_adds_line: bool,
    icon: Option<token_input::Icon>,
    start: Vec<AnyElement>,
    rules: Option<Rules>,
    files: Files,
    choose: Option<Choose>,
    stop: Option<Stop>,
}

impl Composer {
    /// The name is for assistive technology. Put a [`Field`] around the composer to show
    /// a label.
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            field: Field::new(key, name),
            box_style: StyleRefinement::default(),
            hint: SharedString::default(),
            rows: None,
            enter_adds_line: false,
            icon: None,
            start: Vec::new(),
            rules: None,
            files: Files::default(),
            choose: None,
            stop: None,
        }
    }

    file_options!();

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.hint = text.into();
        self
    }

    /// Help shown under the box.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.field = self.field.description(text);
        self
    }

    /// Mark the box invalid and show this in place of the description, such as why a
    /// file was refused.
    pub fn error(mut self, text: impl Into<SharedString>) -> Self {
        self.field = self.field.error(text);
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.field = self.field.density(density);
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field = self.field.disabled(disabled);
        self
    }

    /// The most lines that show. Longer text scrolls.
    pub fn max_rows(mut self, rows: u16) -> Self {
        self.rows = Some(rows.max(1));
        self
    }

    /// Let Enter add a line, and Cmd+Enter or Ctrl+Enter send. Without it Enter sends,
    /// and Shift+Enter adds a line.
    pub fn enter_adds_line(mut self, adds: bool) -> Self {
        self.enter_adds_line = adds;
        self
    }

    /// Draw a glyph before the label of a token, such as one for each kind. It fills a
    /// square as high as the label.
    pub fn icon(mut self, draw: impl Fn(&Token) -> Option<AnyElement> + 'static) -> Self {
        self.icon = Some(std::rc::Rc::new(draw));
        self
    }

    /// Add a control of your own to the start of the row below the text. Disable it
    /// yourself when you disable the composer.
    pub fn start(mut self, control: impl IntoElement) -> Self {
        self.start.push(control.into_any_element());
        self
    }

    /// Take files by button, drop and paste, and show the ones that the app holds.
    /// `on_choose` gets the files that fit the rules, and the ones that do not with the
    /// reason. Pass the reason to [`Composer::error`].
    pub fn files(
        mut self,
        rules: Rules,
        files: impl IntoIterator<Item = FileItem>,
        on_choose: impl Fn(&Chosen, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.rules = Some(rules);
        self.files.items = files.into_iter().collect();
        self.choose = Some(Box::new(on_choose));
        self
    }

    /// While `answering`, the send button is a stop button that calls `on_stop`, and no
    /// message is sent.
    pub fn answering(
        mut self,
        answering: bool,
        on_stop: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.stop = answering.then(|| Box::new(on_stop) as Stop);
        self
    }

    /// Restyle the box.
    pub fn style_box(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.box_style = style(self.box_style);
        self
    }

    /// Restyle the description or error below the box.
    pub fn style_message(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.field = self.field.style_message(style);
        self
    }

    /// `on_send` returns whether the app accepts the message. The text clears only then,
    /// and the app clears its files.
    pub fn build(
        mut self,
        theme: Theme,
        model: &Model,
        on_send: impl Fn(TokenText, &mut Window, &mut App) -> bool + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = theme.with_density(self.field.density.unwrap_or(theme.density));
        self.files.disabled = self.field.disabled;
        let choose = self.choose.take();
        let options = Options {
            rules: self.rules.clone(),
            files: &self.files.uploads(),
            answering: self.stop.is_some(),
            disabled: self.field.disabled,
            enter_adds_line: self.enter_adds_line,
        };
        let on_choose = move |chosen: &Chosen, window: &mut Window, cx: &mut App| {
            if let Some(choose) = &choose {
                choose(chosen, window, cx);
            }
        };
        let shown = model.bind(options, on_send, on_choose, window, cx);
        let (m, over) = (t.metrics.composer, model.dragged());
        let focus = model.editor().focus_handle(cx);
        let surface = Surface {
            focused: focus.is_focused(window),
            invalid: !self.field.error.is_empty(),
            disabled: self.field.disabled,
        };
        let key = self.field.key.clone();
        let look = StyleRefinement::default().rounded(px(t.radii.xl));
        let look = restyle(look, &self.box_style);
        let surface = surface
            .build(&t, &look)
            .id(format!("{key}-box"))
            .debug_selector(|| format!("{key}-box"))
            .aria_label(self.field.name.clone())
            .relative()
            .flex_col()
            .items_stretch()
            .w_full()
            .gap(px(m.gap))
            .p(px(m.inset))
            // Each part dims itself, so that the buttons are not dimmed twice.
            .when(self.field.disabled, |el| {
                el.opacity(1.).border_color(t.field_edge.opacity(DISABLED))
            })
            .when(!self.field.disabled, |el| {
                el.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    // A button inside keeps the press.
                    if !window.default_prevented() {
                        focus.focus(window, cx);
                        window.prevent_default();
                    }
                })
            });
        let surface = restyle(surface, &look)
            .children(self.attached(&t, &shown, window, cx))
            .child(self.text(&t, model, &shown, window, cx))
            .child(self.bar(&t, &shown, cx))
            .children(over.map(|over| self.veil(&t, over)));
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .gap(px(SPACE.inline))
            .child(shown.field(surface))
            .children(self.field.message(&t))
    }

    fn attached(
        &self,
        t: &Theme,
        shown: &Shown,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Stateful<Div>> {
        if self.files.items.is_empty() {
            return None;
        }
        // Small items leave the room to the text.
        let t = t.with_density(Density::Compact);
        let m = t.metrics.composer;
        let key = &self.field.key;
        let rows = self.files.rows(&t, key, shown.files(), window, cx);
        let rows = rows.into_iter().map(|row| row.w(px(m.file)).max_w_full());
        let list = list(key).flex().flex_wrap().gap(px(m.gap));
        Some(shown.files().list(list).children(rows))
    }

    fn text(
        &mut self,
        t: &Theme,
        model: &Model,
        shown: &Shown,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let (font, m) = (t.sizes().field, t.metrics.composer);
        let rows = f32::from(self.rows.unwrap_or(m.rows));
        let look = Box::new(face(t, self.icon.take()));
        let input = text(t, &self.field, self.hint.clone(), Some(look)).grows(true);
        let input = shown
            .input(input)
            .build(model.editor(), window, cx)
            .w_full()
            .min_h(px(font.line_height))
            .max_h(px(font.line_height * rows))
            .text_color(t.ink);
        let key = &self.field.key;
        let around = div()
            .debug_selector(|| format!("{key}-text"))
            .id(format!("{key}-text"))
            .px(px(SPACE.tight))
            .pt(px(SPACE.tight))
            .when(self.field.disabled, |el| el.opacity(DISABLED));
        shown.text(around.child(typography(input, font)))
    }

    fn bar(&mut self, t: &Theme, shown: &Shown, cx: &App) -> Div {
        let size = match t.density {
            Density::Regular => ButtonSize::Sm,
            Density::Compact => ButtonSize::Xs,
        };
        let key = &self.field.key;
        let controls = Controls::new(*t).button_size(size);
        let attach = self.rules.is_some().then(|| {
            let controls = controls.disabled(self.field.disabled);
            let face = controls.symbol_button(
                format!("{key}-attach"),
                "Attach files",
                ButtonKind::Ghost,
                |side| icons::PAPERCLIP.draw(side, t.ink).into_any_element(),
            );
            shown.files().choose(face)
        });
        let stop = self.stop.take();
        let name = if stop.is_some() { "Stop" } else { "Send" };
        let face = controls.status(shown.status(cx)).symbol_button(
            format!("{key}-send"),
            name,
            ButtonKind::Primary,
            |side| {
                if stop.is_some() {
                    icons::STOP_FILL.solid(side).into_any_element()
                } else {
                    icons::ARROW_UP.turned(side, 0.).into_any_element()
                }
            },
        );
        let on_stop = move |window: &mut Window, cx: &mut App| {
            if let Some(stop) = &stop {
                stop(window, cx);
            }
        };
        let start = div()
            .flex()
            .flex_1()
            .flex_wrap()
            .items_center()
            .min_w_0()
            .gap(px(SPACE.tight))
            .children(attach)
            // A button keeps to the top of a row, so each gets a box to center.
            .children((self.start.drain(..)).map(|control| div().min_w_0().child(control)));
        div()
            .flex()
            .items_end()
            .gap(px(t.metrics.composer.gap))
            .child(start)
            .child(shown.action(face, on_stop, cx))
    }

    /// Covers the box while files are over it.
    fn veil(&self, t: &Theme, over: Fit) -> Div {
        let (edge, tint, ink) = verdict_colors(t, over);
        let words = self.rules.as_ref().map(|rules| verdict(rules, over));
        typography(div(), t.control().font)
            .absolute()
            // Over the border of the box, which an inset starts inside of.
            .inset(px(-1.))
            .flex()
            .items_center()
            .justify_center()
            .px(px(t.metrics.composer.inset))
            .rounded(px(t.radii.xl))
            .border_1()
            .border_color(edge)
            .bg(overlay(t.bg, overlay(t.field, tint)))
            .text_center()
            .text_color(ink)
            .children(words)
    }
}
