// SPDX-License-Identifier: MIT-0

//! Pick a color by dragging, typing or choosing a preset. Keep a [`Model`] in
//! the view and subscribe to its [`Event`]. It fits in a page or a popover.

use gpui::{
    App, Background, BoxShadow, Context, Div, Entity, EventEmitter, Focusable, Hsla, MouseButton,
    Rgba, Role, SharedString, Stateful, StyleRefinement, Window, checkerboard, div,
    linear_color_stop, linear_gradient, prelude::*, px, relative,
};
pub use leno_gpui::color::{Color, Format};
use leno_gpui::{
    area::{Area, Change, Steps},
    input::{self, Editor},
    tabs::Group,
};

use super::{
    field_box::Surface,
    list_row::{Mark, mark},
    slider::{self, Slider},
    style::{Theme, ring, typography},
    theme::{DISABLED, Density, FOCUS, SPACE, TYPE},
};

// Names that assistive technology reads, and the message for a text that is no color.
const AREA: &str = "Saturation and brightness";
const HUE: &str = "Hue";
const OPACITY: &str = "Opacity";
const TEXT: &str = "Color value";
const PREVIEW: &str = "Selected color";
const PRESETS: &str = "Presets";
const INVALID: &str = "Enter a color, such as #3b82f6";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The color moved, and a drag may still move it or put it back. Call
    /// [`Model::set`] to refuse or adjust it.
    Change,
    /// A drag, key, text or preset settled on the color. Save it here.
    Commit,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Rules {
    opacity: bool,
    format: Format,
    disabled: bool,
    rtl: bool,
}

/// The color, and the state of each control.
pub struct Model {
    id: SharedString,
    color: Color,
    area: Area,
    hue: slider::Model,
    opacity: slider::Model,
    text: Entity<Editor>,
    invalid: bool,
    rules: Rules,
}

impl EventEmitter<Event> for Model {}

impl Model {
    pub fn new(
        id: impl Into<SharedString>,
        color: Color,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = id.into();
        // No step, so a color keeps its exact values until a key moves it.
        let percent = Steps::new(0., 100., 0.);
        let text = cx.new(|cx| Editor::new("", window, cx));
        cx.subscribe_in(&text, window, |this, text, event, window, cx| match event {
            input::Event::Change => {
                this.invalid = false;
                cx.notify();
            }
            input::Event::Submit => this.read(true, window, cx),
            // An inactive window keeps what was typed.
            input::Event::Focus(false) if !text.focus_handle(cx).is_focused(window) => {
                this.read(false, window, cx);
            }
            input::Event::Focus(_) => {}
        })
        .detach();
        let mut model = Self {
            area: Area::new(format!("{id}-area"), [0.; 2], percent, percent, cx),
            hue: slider::Model::new(format!("{id}-hue"), Steps::new(0., 360., 0.), [0.], cx),
            opacity: slider::Model::new(format!("{id}-opacity"), percent, [0.], cx),
            id,
            color,
            text,
            invalid: false,
            rules: Rules::default(),
        };
        model.show(window, cx);
        model
    }

    pub fn color(&self) -> Color {
        self.color
    }

    /// Replace the color without an event. A gray keeps the hue from before.
    pub fn set(&mut self, color: Color, window: &mut Window, cx: &mut Context<Self>) {
        self.color = color.keeping(self.color);
        self.show(window, cx);
    }

    fn written(&self) -> String {
        self.color.format(self.rules.format)
    }

    /// Bring every control to the color.
    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let color = self.color;
        // A control that is being dragged has the value already.
        let far = |a: f32, b: f32| (a - b).abs() > 0.001;
        let [x, y] = [color.saturation() * 100., color.brightness() * 100.];
        let [old_x, old_y] = self.area.value();
        if far(x, old_x) || far(y, old_y) {
            self.area.set_value([x, y]);
        }
        for (slider, value) in [
            (&self.hue, color.hue()),
            (&self.opacity, color.alpha() * 100.),
        ] {
            if far(slider.value(), value) {
                slider.set_values([value], cx);
            }
        }
        self.write(window, cx);
        cx.notify();
    }

    fn write(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let written = self.written();
        self.text.update(cx, |text, cx| {
            if text.text() != written {
                text.set_text(written, window, cx);
            }
        });
        self.invalid = false;
    }

    fn take(&mut self, color: Color, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        self.color = color;
        self.show(window, cx);
        cx.emit(match change {
            Change::Live => Event::Change,
            Change::Commit => Event::Commit,
        });
    }

    /// Take the typed text. `stay` keeps one that is no color, with an error.
    fn read(&mut self, stay: bool, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text.read(cx).text();
        if text == self.written() {
            return;
        }
        let Some(mut color) = Color::parse(text) else {
            if stay {
                self.invalid = true;
                cx.notify();
            } else {
                self.write(window, cx);
            }
            return;
        };
        if !self.rules.opacity {
            color = color.with_alpha(1.);
        }
        if color.looks_like(self.color) {
            self.write(window, cx);
        } else {
            self.choose(color, window, cx);
        }
    }

    fn choose(&mut self, color: Color, window: &mut Window, cx: &mut Context<Self>) {
        let color = color.keeping(self.color);
        self.take(color, Change::Live, window, cx);
        self.take(color, Change::Commit, window, cx);
    }

    fn configure(&mut self, rules: Rules, window: &mut Window, cx: &mut Context<Self>) {
        if self.rules == rules {
            return;
        }
        let format = self.rules.format != rules.format;
        self.rules = rules;
        self.area.set_disabled(rules.disabled);
        self.area.set_rtl(rules.rtl);
        for slider in [&self.hue, &self.opacity] {
            slider.set_disabled(rules.disabled);
            slider.set_rtl(rules.rtl);
        }
        if format {
            self.write(window, cx);
        }
    }
}

/// Appearance and options for one picker. It fills its container's width.
#[must_use]
pub struct ColorPicker {
    theme: Theme,
    name: SharedString,
    rules: Rules,
    swatches: Vec<(SharedString, Color)>,
}

impl ColorPicker {
    pub fn new(theme: Theme, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            name: name.into(),
            rules: Rules::default(),
            swatches: Vec::new(),
        }
    }

    /// Add a slider for opacity. Without it, a typed opacity is dropped.
    pub fn opacity(mut self, opacity: bool) -> Self {
        self.rules.opacity = opacity;
        self
    }

    /// How the text is written. Typing takes every format.
    pub fn format(mut self, format: Format) -> Self {
        self.rules.format = format;
        self
    }

    /// Offer preset colors, each with a name.
    pub fn swatches<N: Into<SharedString>>(
        mut self,
        swatches: impl IntoIterator<Item = (N, Color)>,
    ) -> Self {
        self.swatches = swatches
            .into_iter()
            .map(|(name, color)| (name.into(), color))
            .collect();
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.rules.disabled = disabled;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rules.rtl = rtl;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    pub fn build(self, model: &Entity<Model>, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let rules = self.rules;
        if model.read(cx).rules != rules {
            model.update(cx, |model, cx| model.configure(rules, window, cx));
        }
        let id = model.read(cx).id.clone();
        div()
            .debug_selector(|| id.to_string())
            .id(id)
            .role(Role::Group)
            .aria_label(self.name.clone())
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.))
            .gap(px(SPACE.group))
            .child(self.area(model, window, cx))
            .child(self.hue(model, window, cx))
            .when(rules.opacity, |el| el.child(self.alpha(model, window, cx)))
            .child(self.text(model, window, cx))
            .when(!self.swatches.is_empty(), |el| {
                el.child(self.presets(model, cx))
            })
    }

    fn area(&self, model: &Entity<Model>, window: &Window, cx: &App) -> Stateful<Div> {
        let (t, m) = (&self.theme, self.theme.metrics.color_picker);
        let this = model.read(cx);
        let (area, color) = (&this.area, this.color);
        let send = {
            let model = model.clone();
            move |change, [x, y]: [f32; 2], window: &mut Window, cx: &mut App| {
                model.update(cx, |this, cx| {
                    let color = this.color.with_saturation(x / 100.);
                    this.take(color.with_brightness(y / 100.), change, window, cx);
                });
            }
        };
        let layer = |fill: Background| div().absolute().inset_0().rounded(px(t.radii.md)).bg(fill);
        // In browsers and on Linux, GPUI mixes two colors wrongly, but not one color
        // that fades.
        let fade = |angle, from: Color, to: Color| {
            linear_gradient(
                angle,
                linear_color_stop(ink(from), 0.),
                linear_color_stop(ink(to), 1.),
            )
        };
        let across = if this.rules.rtl { 270. } else { 90. };
        let (white, black) = (Color::WHITE, Color::BLACK);
        let pure = Color::hsv(color.hue(), 1., 1.);

        let [x, y] = area.position();
        let ringed = area.is_dragging() || area.is_focus_visible(window);
        let reach = t.metrics.slider.reach;
        let hit = m.thumb + 2. * reach;
        let halo = FOCUS.width + FOCUS.offset;
        let id = area.id();
        let knob = div()
            .size(px(m.thumb))
            .rounded_full()
            .bg(ink(color.with_alpha(1.)))
            .border(px(FOCUS.width))
            .border_color(t.thumb)
            .shadow(vec![
                ring(t.thumb_edge_hover, 0.5),
                BoxShadow::new(px(0.), px(1.), t.thumb_shadow).blur_radius(px(2.)),
            ]);
        let thumb = div()
            .id("thumb")
            .debug_selector(|| format!("{id}-thumb"))
            .aria_label(AREA)
            .absolute()
            .left(relative(x))
            .top(relative(y))
            .ml(px(-hit / 2.))
            .mt(px(-hit / 2.))
            .size(px(hit))
            .flex()
            .items_center()
            .justify_center()
            .when(ringed, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset(px(reach - halo))
                        .rounded_full()
                        .border(px(FOCUS.width))
                        .border_color(t.focus)
                        .bg(t.bg),
                )
            })
            .child(div().relative().child(knob).children(self.veil(m.thumb)));
        let surface = div()
            .id(area.id())
            .debug_selector(|| id.to_string())
            .aria_label(AREA)
            .relative()
            .flex_none()
            .w_full()
            .h(px(m.height))
            .child(layer(ink(pure).into()))
            .child(layer(fade(across, white, white.with_alpha(0.))))
            .child(layer(fade(180., black.with_alpha(0.), black)))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(t.radii.md))
                    .border_1()
                    .border_color(t.thumb_edge),
            )
            .children(self.veil(t.radii.md));
        let said = format!(
            "Saturation {}%, brightness {}%",
            (color.saturation() * 100.).round(),
            (color.brightness() * 100.).round()
        );
        let surface = surface.child(area.thumb(thumb, said, send.clone()));
        area.control(surface, send)
    }

    /// A slider over a strip of colors. `strip` goes from its least value to its
    /// most, and its ends reach past the centers of the thumb's travel.
    fn rail(
        &self,
        slider: Slider,
        model: &slider::Model,
        mut strip: Vec<[Hsla; 2]>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let (t, m) = (&self.theme, self.theme.metrics.slider);
        if self.rules.rtl {
            strip.reverse();
            for part in &mut strip {
                part.reverse();
            }
        }
        // Half a circle, because a corner is never rounder than half its element's width.
        let cap = |color: Option<Hsla>, place: fn(Div) -> Div| {
            let circle = div().absolute().top_0().size(px(m.thumb)).rounded_full();
            let circle = circle.when_some(color, Styled::bg);
            let half = div().absolute().top_0().bottom_0().w(px(m.inset()));
            place(half).overflow_hidden().child(place(circle))
        };
        let first = strip.first().map(|part| part[0]);
        let last = strip.last().map(|part| part[1]);
        let none = t.bg.alpha(0.);
        let slider = slider
            .style_track(|s| {
                s.top_0()
                    .h(px(m.thumb))
                    .bg(none)
                    .shadow(Vec::new())
                    .border_1()
                    .border_color(t.thumb_edge)
            })
            .style_range(|s| s.bg(none))
            .build(model, window, cx);
        let middle = div()
            .absolute()
            .inset_0()
            .mx(px(m.inset()))
            .flex()
            .children(strip.into_iter().map(|[from, to]| {
                let solid = from.a >= 1. && to.a >= 1.;
                let (under, start) = if solid {
                    (from, to.alpha(0.))
                } else {
                    (none, from)
                };
                let fade =
                    linear_gradient(90., linear_color_stop(start, 0.), linear_color_stop(to, 1.));
                let over = div().size_full().bg(fade);
                div().flex_1().h_full().bg(under).child(over)
            }));
        let colors = div()
            .absolute()
            .inset_0()
            .child(cap(first, Styled::left_0))
            .child(cap(last, Styled::right_0))
            .child(middle)
            .children(self.veil(m.thumb));
        div().relative().flex_none().child(colors).child(slider)
    }

    fn hue(&self, model: &Entity<Model>, window: &mut Window, cx: &mut App) -> Div {
        let turn = [0., 60., 120., 180., 240., 300., 360.];
        let pure = |hue| ink(Color::hsv(hue, 1., 1.));
        let strip = turn.windows(2).map(|part| [pure(part[0]), pure(part[1])]);
        let send = |change| {
            let model = model.clone();
            move |values: &[f32], window: &mut Window, cx: &mut App| {
                let Some(&hue) = values.first() else { return };
                model.update(cx, |this, cx| {
                    this.take(this.color.with_hue(hue), change, window, cx);
                });
            }
        };
        let slider = Slider::new(self.theme, HUE)
            .value_text(|hue| format!("{} degrees", hue.round()))
            .on_change(send(Change::Live))
            .on_commit(send(Change::Commit));
        let bound = model.read(cx).hue.clone();
        self.rail(slider, &bound, strip.collect(), window, cx)
    }

    fn alpha(&self, model: &Entity<Model>, window: &mut Window, cx: &mut App) -> Div {
        let color = model.read(cx).color;
        let strip = vec![[ink(color.with_alpha(0.)), ink(color.with_alpha(1.))]];
        let send = |change| {
            let model = model.clone();
            move |values: &[f32], window: &mut Window, cx: &mut App| {
                let Some(&alpha) = values.first() else { return };
                model.update(cx, |this, cx| {
                    this.take(this.color.with_alpha(alpha / 100.), change, window, cx);
                });
            }
        };
        let slider = Slider::new(self.theme, OPACITY)
            .value_text(|alpha| format!("{}%", alpha.round()))
            .on_change(send(Change::Live))
            .on_commit(send(Change::Commit));
        let bound = model.read(cx).opacity.clone();
        let rail = self.rail(slider, &bound, strip, window, cx);
        let checks = self.checks().absolute().inset_0().rounded_full();
        div().relative().flex_none().child(checks).child(rail)
    }

    /// Dims the disabled colors below it. Opacity would apply to each of their
    /// layers and let them show through each other.
    fn veil(&self, radius: f32) -> Option<Div> {
        let veil = div().absolute().inset_0().rounded(px(radius));
        let veil = veil.bg(self.theme.bg.alpha(1. - DISABLED));
        self.rules.disabled.then_some(veil)
    }

    /// The pattern that shows through a color with opacity.
    fn checks(&self) -> Div {
        let t = &self.theme;
        let board = div().absolute().inset_0().rounded_full();
        div()
            .bg(t.thumb)
            .child(board.bg(checkerboard(t.thumb_edge_hover, 2. * SPACE.inline)))
    }

    /// A color over the pattern.
    fn chip(&self, color: Color, radius: f32) -> Div {
        let t = &self.theme;
        let layer = || div().absolute().inset_0().rounded(px(radius));
        div()
            .relative()
            .flex_none()
            .rounded(px(radius))
            .when(color.alpha() < 1., |el| {
                el.child(layer().bg(t.thumb))
                    .child(layer().bg(checkerboard(t.thumb_edge_hover, 2. * SPACE.inline)))
            })
            .child(layer().bg(ink(color)).border_1().border_color(t.thumb_edge))
    }

    fn text(&self, model: &Entity<Model>, window: &mut Window, cx: &mut App) -> Div {
        let t = &self.theme;
        let (font, control) = (t.sizes().field, t.control());
        let this = model.read(cx);
        let (id, color, written) = (this.id.clone(), this.color, this.written());
        let (editor, invalid) = (this.text.clone(), this.invalid);
        let error = if invalid { INVALID } else { "" };
        let focus = editor.focus_handle(cx);
        let keys = model.clone();
        let key = format!("{id}-text");
        let input = input::Input::new(key.clone(), TEXT)
            .error(error)
            .colors(t.muted, t.accent.alpha(0.18))
            .disabled(self.rules.disabled)
            .on_key(move |event, window, cx| {
                // Escape puts the text back first, and then closes a popover.
                event.keystroke.key == "escape"
                    && keys.update(cx, |this, cx| {
                        let typed = this.text.read(cx).text() != this.written();
                        this.write(window, cx);
                        cx.notify();
                        typed
                    })
            })
            .build(&editor, window, cx)
            .flex_1()
            .h(px(font.line_height))
            .text_color(t.ink);
        let surface = Surface {
            focused: focus.is_focused(window),
            invalid,
            disabled: self.rules.disabled,
        };
        let field = surface
            .build(t, &StyleRefinement::default())
            .flex_1()
            .h(px(control.height))
            .px(px(control.padding))
            .when(!self.rules.disabled, |el| {
                el.cursor_text()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        focus.focus(window, cx);
                    })
            })
            .child(typography(input, font));
        let preview = self
            .chip(color, control.radius)
            .size(px(control.height))
            .debug_selector(|| format!("{id}-preview"))
            .id("preview")
            .role(Role::Image)
            .aria_label(PREVIEW)
            .aria_value(written);
        let message = div()
            .id(format!("{key}-error"))
            .debug_selector(|| format!("{key}-error"))
            .role(Role::Alert)
            .aria_label(error)
            .text_color(t.error)
            .child(error);
        div()
            .flex()
            .flex_col()
            .gap(px(SPACE.inline))
            .child(
                div()
                    .flex()
                    .when(self.rules.rtl, Styled::flex_row_reverse)
                    .items_center()
                    .gap(px(SPACE.stack))
                    .child(preview)
                    .child(field),
            )
            .when(invalid, |el| el.child(typography(message, TYPE.small)))
    }

    fn presets(&self, model: &Entity<Model>, cx: &App) -> impl IntoElement {
        let t = &self.theme;
        let side = t.metrics.color_picker.swatch;
        let this = model.read(cx);
        let id = this.id.clone();
        let key = |at| SharedString::from(format!("{id}-swatch-{at}"));
        let mut group = Group::radios(format!("{id}-presets"), PRESETS)
            .rtl(self.rules.rtl)
            .disabled(self.rules.disabled);
        for (at, (name, _)) in self.swatches.iter().enumerate() {
            group = group.item(key(at), name.clone(), true);
        }
        let colors: Vec<_> = self.swatches.iter().map(|(_, color)| *color).collect();
        let at = colors.iter().position(|color| color.looks_like(this.color));
        let chosen = at.map_or_else(SharedString::default, key);
        let keys: Vec<_> = (0..colors.len()).map(key).collect();
        let color = {
            let (colors, keys) = (colors, keys);
            move |key: &SharedString| {
                let at = keys.iter().position(|other| other == key)?;
                colors.get(at).copied()
            }
        };
        let find = color.clone();
        let model = model.clone();
        group.bind(
            div()
                .flex()
                .when(self.rules.rtl, Styled::flex_row_reverse)
                .flex_wrap()
                .gap(px(SPACE.inline)),
            &chosen,
            |el, item, active| {
                let color = find(&item.key).unwrap_or_default();
                let chip = self
                    .chip(color, t.radii.sm)
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(active, |el| {
                        let check = mark(Mark::Check, ink(mark_on(color)), side - SPACE.stack);
                        el.child(div().relative().child(check))
                    });
                let shown = item.key.clone();
                el.debug_selector(move || shown.to_string())
                    .size(px(side))
                    .rounded(px(t.radii.sm))
                    .focus_visible(|s| {
                        // A gap of the background keeps the ring apart from the color.
                        s.shadow(vec![
                            ring(t.focus, FOCUS.width + FOCUS.offset),
                            ring(t.bg, FOCUS.offset),
                        ])
                    })
                    .child(chip)
                    .children(self.veil(t.radii.sm))
            },
            move |key, window, cx| {
                if let Some(color) = color(key) {
                    model.update(cx, |this, cx| {
                        if !color.looks_like(this.color) {
                            this.choose(color, window, cx);
                        }
                    });
                }
            },
        )
    }
}

fn ink(color: Color) -> Hsla {
    let [r, g, b] = color.to_rgb();
    Rgba {
        r,
        g,
        b,
        a: color.alpha(),
    }
    .into()
}

/// White or black, whichever shows better on the color over a light pattern.
fn mark_on(color: Color) -> Color {
    let alpha = color.alpha();
    let seen = color.to_rgb().map(|part| part * alpha + 1. - alpha);
    let seen = Color::rgb(seen);
    if seen.contrast(Color::WHITE) > seen.contrast(Color::BLACK) {
        Color::WHITE
    } else {
        Color::BLACK
    }
}
