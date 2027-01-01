// SPDX-License-Identifier: MIT-0

//! Pick a color by dragging, typing or choosing a preset. Keep a [`Model`] in
//! app state and pass every [`Event`] to [`Model::on`], which returns true once
//! a change is committed. It fits in a page or a popover.

use std::f32::consts::{FRAC_PI_2, PI};

use super::field_box::{Look, field_box, field_line};
use super::icons;
use super::slider::{self, Slider};
use super::style::{Theme, disable_if, label, text_style};
use super::theme::{DISABLED, Density, FOCUS, SPACE, TYPE};
use leno_rune::area::{self, Area, Steps};
pub use leno_rune::color::{Color, Format};
use leno_rune::{button::Status, input, radio};
use rune::{
    Color as Ink, Direction, El, Key, LiveRegion, Shadow, Shape, Spring, TextEdit, Tx, canvas_with,
    col, el, icon, row, text_input,
};

// Names that assistive technology reads, and the message for a text that is no color.
const AREA: &str = "Saturation and brightness";
const HUE: &str = "Hue";
const OPACITY: &str = "Opacity";
const TEXT: &str = "Color value";
const PREVIEW: &str = "Selected color";
const PRESETS: &str = "Presets";
const INVALID: &str = "Enter a color, such as #3b82f6";

/// Something the user did to one of the controls.
#[derive(Clone, Debug)]
pub struct Event {
    kind: Kind,
    rules: Rules,
}

#[derive(Clone, Debug)]
enum Kind {
    Area(area::Event),
    Hue(slider::Event),
    Opacity(slider::Event),
    Text(input::Event),
    Pick(Color),
}

#[derive(Clone, Copy, Debug, Default)]
struct Rules {
    opacity: bool,
    disabled: bool,
    rtl: bool,
}

/// The color, and the state of each control.
#[derive(Clone, Debug)]
pub struct Model {
    key: String,
    color: Color,
    format: Format,
    area: Area,
    hue: slider::Model,
    opacity: slider::Model,
    text: TextEdit,
    invalid: bool,
}

impl Model {
    pub fn new(key: impl Into<String>, color: Color) -> Self {
        let key = key.into();
        // No step, so a color keeps its exact values until a key moves it.
        let percent = Steps::new(0.0, 100.0, 0.0);
        let turn = Steps::new(0.0, 360.0, 0.0);
        let mut model = Self {
            area: Area::new(format!("{key}-area"), [0.0; 2], percent, percent),
            hue: slider::Model::new(format!("{key}-hue"), turn, [0.0]),
            opacity: slider::Model::new(format!("{key}-opacity"), percent, [0.0]),
            key,
            color,
            format: Format::default(),
            text: TextEdit::new(""),
            invalid: false,
        };
        model.show();
        model
    }

    /// How the text is written. Typing takes every format.
    #[must_use]
    pub fn with_format(mut self, format: Format) -> Self {
        self.set_format(format);
        self
    }

    pub fn set_format(&mut self, format: Format) {
        self.format = format;
        self.write();
    }

    pub fn color(&self) -> Color {
        self.color
    }

    /// Replace the color, such as to refuse or adjust a change. A drag goes on,
    /// and a gray keeps the hue from before.
    pub fn set(&mut self, color: Color) {
        self.color = color.keeping(self.color);
        self.show();
    }

    /// Returns true when a changed color is committed. A drag changes it in place,
    /// and may still put it back.
    pub fn on(&mut self, event: Event, tx: &mut Tx) -> bool {
        let Event { kind, rules } = event;
        self.follow(rules);
        match kind {
            Kind::Area(event) => {
                let before = self.area.value();
                let done = self.area.on(event, tx);
                let [x, y] = self.area.value();
                if ![x, y].eq(&before) {
                    let color = self.color.with_saturation(x / 100.0);
                    self.take(color.with_brightness(y / 100.0));
                }
                done
            }
            Kind::Hue(event) => {
                let (moved, done) = slide(&mut self.hue, event, tx);
                if let Some(hue) = moved {
                    self.take(self.color.with_hue(hue));
                }
                done
            }
            Kind::Opacity(event) => {
                let (moved, done) = slide(&mut self.opacity, event, tx);
                if let Some(alpha) = moved {
                    self.take(self.color.with_alpha(alpha / 100.0));
                }
                done
            }
            Kind::Text(input::Event::Change) => {
                self.invalid = false;
                false
            }
            Kind::Text(input::Event::Submit) => self.read(true, rules.opacity),
            Kind::Text(input::Event::Focus(false)) => self.read(false, rules.opacity),
            Kind::Text(input::Event::Focus(true)) => false,
            Kind::Pick(color) => self.choose(color),
        }
    }

    fn follow(&mut self, rules: Rules) {
        self.area.disabled = rules.disabled;
        self.area.rtl = rules.rtl;
        for slider in [&mut self.hue, &mut self.opacity] {
            slider.disabled = rules.disabled;
            slider.rtl = rules.rtl;
        }
    }

    fn written(&self) -> String {
        self.color.format(self.format)
    }

    /// Bring every control to the color.
    fn show(&mut self) {
        let color = self.color;
        // A control that is being dragged has the value already.
        let far = |a: f32, b: f32| (a - b).abs() > 0.001;
        let [x, y] = [color.saturation() * 100.0, color.brightness() * 100.0];
        let [old_x, old_y] = self.area.value();
        if far(x, old_x) || far(y, old_y) {
            self.area.set([x, y]);
        }
        for (slider, value) in [
            (&mut self.hue, color.hue()),
            (&mut self.opacity, color.alpha() * 100.0),
        ] {
            if slider.values.first().is_none_or(|old| far(*old, value)) {
                slider.values = vec![value];
            }
        }
        self.write();
    }

    fn write(&mut self) {
        let written = self.written();
        if self.text.text != written {
            self.text.replace_text(written);
        }
        self.invalid = false;
    }

    fn take(&mut self, color: Color) {
        self.color = color;
        self.show();
    }

    /// Take the typed text. `stay` keeps one that is no color, with an error.
    fn read(&mut self, stay: bool, opacity: bool) -> bool {
        if self.text.text == self.written() {
            return false;
        }
        let Some(mut color) = Color::parse(&self.text.text) else {
            if stay {
                self.invalid = true;
            } else {
                self.write();
            }
            return false;
        };
        if !opacity {
            color = color.with_alpha(1.0);
        }
        self.choose(color)
    }

    fn choose(&mut self, color: Color) -> bool {
        let new = !color.looks_like(self.color);
        if new {
            self.take(color.keeping(self.color));
        } else {
            self.write();
        }
        new
    }

    /// Put a typed text back. Returns false if there is none.
    fn revert(&mut self) -> bool {
        let typed = !self.text.is_composing() && self.text.text != self.written();
        if typed {
            self.write();
        }
        typed
    }
}

/// The value if it moved, and whether it was committed.
fn slide(slider: &mut slider::Model, event: slider::Event, tx: &mut Tx) -> (Option<f32>, bool) {
    let before = slider.values.first().copied();
    let done = slider.on(event, tx);
    let after = slider.values.first().copied();
    (after.filter(|_| after != before), done)
}

/// Appearance and options for one picker. It fills its container's width.
#[must_use]
pub struct ColorPicker<'a> {
    theme: Theme,
    name: &'a str,
    rules: Rules,
    swatches: &'a [(&'a str, Color)],
}

impl<'a> ColorPicker<'a> {
    pub fn new(theme: Theme, name: &'a str) -> Self {
        Self {
            theme,
            name,
            rules: Rules::default(),
            swatches: &[],
        }
    }

    /// Add a slider for opacity. Without it, a typed opacity is dropped.
    pub fn opacity(mut self, opacity: bool) -> Self {
        self.rules.opacity = opacity;
        self
    }

    /// Offer preset colors, each with a name.
    pub fn swatches(mut self, swatches: &'a [(&'a str, Color)]) -> Self {
        self.swatches = swatches;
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

    /// Draw the model's color. `get` must return the same model.
    pub fn build<S: 'static>(
        &self,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let mut shown = model.clone();
        shown.follow(self.rules);
        let mut root = col()
            .key(model.key.as_str())
            .role("group")
            .label(self.name)
            .w_full()
            .min_w(0.0)
            .gap(SPACE.group)
            .child(self.area(&shown, send.clone()))
            .child(self.hue(&shown, send.clone()));
        if self.rules.opacity {
            root = root.child(self.alpha(&shown, send.clone()));
        }
        root = root.child(self.text(&shown, get, send.clone()));
        if !self.swatches.is_empty() {
            root = root.child(self.presets(&shown, send));
        }
        root
    }

    fn event(&self, kind: Kind) -> Event {
        Event {
            kind,
            rules: self.rules,
        }
    }

    /// Rows that start on the right when the picker is mirrored.
    fn direction(&self) -> Direction {
        if self.rules.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        }
    }

    fn area<S: 'static>(
        &self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let (t, m) = (&self.theme, self.theme.metrics.color_picker);
        let (area, color) = (&model.area, model.color);
        let rules = self.rules;
        let send = move |s: &mut S, event, tx: &mut Tx| {
            let kind = Kind::Area(event);
            send(s, Event { kind, rules }, tx);
        };
        let (radius, rtl) = (t.radii.md, rules.rtl);
        // Rune mixes the stops of a gradient in linear light, so enough of them
        // follow the steps of saturation.
        let across = blend(|at| {
            let saturation = if rtl { 1.0 - at } else { at };
            ink(Color::hsv(color.hue(), saturation, 1.0))
        });
        let black = [(0.0, Ink::BLACK.alpha(0.0)), (1.0, Ink::BLACK)];
        let layer = || cover(el()).radius(radius).instant_changes();

        let hit = m.thumb + 2.0 * t.metrics.slider.reach;
        let key = area.thumb_key();
        let mut face = el()
            .key(format!("{key}-face"))
            .size(m.thumb, m.thumb)
            .radius(m.thumb / 2.0)
            .fill(ink(color.with_alpha(1.0)))
            .instant_changes()
            .border(FOCUS.width, t.thumb)
            .box_shadow(Shadow {
                spread: 0.5,
                color: t.thumb_edge_hover,
                ..Shadow::default()
            })
            .shadow(1.0, 2.0, t.thumb_shadow)
            .focus_ring_for(key, FOCUS.width, FOCUS.offset, t.focus);
        if area.dragging() {
            face = face.focus_ring_always();
        }
        // The margins give it no size, so its center sits on the color.
        let thumb = row()
            .size(hit, hit)
            .mx(-hit / 2.0)
            .my(-hit / 2.0)
            .center()
            .no_focus_ring()
            .label(AREA)
            .child(face);
        let said = format!(
            "Saturation {}%, brightness {}%",
            (color.saturation() * 100.0).round(),
            (color.brightness() * 100.0).round()
        );
        let thumb = area::thumb(thumb, area, said, send.clone()).motion(Spring::NONE);
        let [x, y] = area.position();
        let place = cover(col())
            .child(el().grow(y))
            .child(
                row()
                    .w_full()
                    .child(el().grow(x))
                    .child(thumb)
                    .child(el().grow(1.0 - x))
                    .instant_changes(),
            )
            .child(el().grow(1.0 - y))
            .instant_changes();
        let mut surface = row()
            .dir(Direction::Ltr)
            .label(AREA)
            .w_full()
            .h(m.height)
            .child(layer().linear_gradient(FRAC_PI_2, across))
            .child(layer().linear_gradient(PI, black))
            .child(layer().border(1.0, t.thumb_edge))
            .child(place);
        if self.rules.disabled {
            surface = surface.opacity(DISABLED);
        }
        area::control(surface, area, send)
    }

    /// A slider over a strip of colors, which go from its least value to its most.
    fn rail<S: 'static>(
        &self,
        slider: Slider<'_>,
        model: &slider::Model,
        mut strip: Vec<(f32, Ink)>,
        checked: bool,
        send: impl Fn(&mut S, slider::Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let (t, m) = (&self.theme, self.theme.metrics.slider);
        let radius = m.thumb / 2.0;
        if self.rules.rtl {
            strip.reverse();
            for (at, _) in &mut strip {
                *at = 1.0 - *at;
            }
        }
        // The ends reach past the centers of the thumb's travel.
        let end = |stop: Option<&(f32, Ink)>| {
            let color = stop.map_or(Ink::TRANSPARENT, |(_, color)| *color);
            el().w(m.inset()).h_full().fill(color).instant_changes()
        };
        let colors = || {
            cover(row())
                .child(end(strip.first()))
                .child(
                    el().grow(1.0)
                        .h_full()
                        .linear_gradient(FRAC_PI_2, &strip)
                        .instant_changes(),
                )
                .child(end(strip.last()))
        };
        let track = |track: El| {
            let side = Some(0.0);
            let mut track = track
                .pin(side, side, side, side)
                .radius(radius)
                .fill(Ink::TRANSPARENT)
                .clip_corners([radius; 4]);
            if checked {
                track = track.child(self.checks());
            }
            track
                .child(colors())
                .child(cover(el()).radius(radius).border(1.0, t.thumb_edge))
        };
        let rail = slider
            .style_track(&track)
            .style_range(&|range| range.fill(Ink::TRANSPARENT))
            .build(model, send);
        row().dir(Direction::Ltr).w_full().child(rail)
    }

    fn hue<S: 'static>(
        &self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let rules = self.rules;
        let strip = blend(|at| ink(Color::hsv(at * 360.0, 1.0, 1.0)));
        let said = |hue: f32| format!("{} degrees", hue.round());
        let slider = Slider::new(self.theme, HUE).value_text(&said);
        self.rail(slider, &model.hue, strip, false, move |s, event, tx| {
            let kind = Kind::Hue(event);
            send(s, Event { kind, rules }, tx);
        })
    }

    fn alpha<S: 'static>(
        &self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let rules = self.rules;
        let color = ink(model.color);
        let strip = vec![(0.0, color.alpha(0.0)), (1.0, color.alpha(1.0))];
        let said = |alpha: f32| format!("{}%", alpha.round());
        let slider = Slider::new(self.theme, OPACITY).value_text(&said);
        self.rail(slider, &model.opacity, strip, true, move |s, event, tx| {
            let kind = Kind::Opacity(event);
            send(s, Event { kind, rules }, tx);
        })
    }

    /// The pattern that shows through a color with opacity.
    fn checks(&self) -> El {
        let (white, gray) = (self.theme.thumb, self.theme.thumb_edge_hover);
        let side = SPACE.inline;
        let pattern = canvas_with(move |[w, h], _| {
            let mut shape = Shape::new().rect([0.0, 0.0, w, h], white);
            let (mut y, mut odd) = (0.0, false);
            while y < h {
                let mut x = if odd { side } else { 0.0 };
                while x < w {
                    shape = shape.rect([x, y, side.min(w - x), side.min(h - y)], gray);
                    x += 2.0 * side;
                }
                y += side;
                odd = !odd;
            }
            shape
        });
        cover(pattern).a11y_hidden()
    }

    /// A color, over a pattern if it shows through.
    fn chip(&self, color: Color, radius: f32) -> El {
        let t = &self.theme;
        let mut chip = row().radius(radius).clip_corners([radius; 4]);
        if color.alpha() < 1.0 {
            chip = chip.child(self.checks());
        }
        chip.child(
            cover(el())
                .radius(radius)
                .fill(ink(color))
                .border(1.0, t.thumb_edge)
                .instant_changes(),
        )
    }

    fn text<S: 'static>(
        &self,
        model: &Model,
        get: impl Fn(&mut S) -> &mut Model + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let (t, rules) = (&self.theme, self.rules);
        let (font, control) = (t.sizes().field, t.control());
        let key = format!("{}-text", model.key);
        let error = format!("{key}-error");
        let keys = get.clone();
        let mut editor = text_input(&model.text, text_style(font))
            .key(key.as_str())
            .label(TEXT)
            .color(t.ink)
            .grow(1.0)
            .shrink()
            .h_full()
            .py((control.height - font.line_height) / 2.0)
            .disabled(rules.disabled)
            .invalid(model.invalid)
            .chain_on_input_key(move |s: &mut S, event, _| {
                // Escape puts the text back first, and then closes a popover.
                event.key == Key::Escape && keys(s).revert()
            });
        if model.invalid {
            editor = editor.described_by(error.as_str());
        }
        let editor = input::control(
            editor,
            move |s: &mut S| &mut get(s).text,
            move |s: &mut S, event, tx| {
                let kind = Kind::Text(event);
                send(s, Event { kind, rules }, tx);
            },
        );
        let look = Look {
            focused: model.text.focused,
            invalid: model.invalid,
            disabled: rules.disabled,
        };
        let field = field_box(t, field_line(t), &key, look)
            .pr(control.padding)
            .child(editor);
        let field = row()
            .dir(Direction::Ltr)
            .grow(1.0)
            .min_w(0.0)
            .child(disable_if(field, rules.disabled));
        let preview = self
            .chip(model.color, control.radius)
            .key(format!("{}-preview", model.key))
            .size(control.height, control.height)
            .role("image")
            .label(PREVIEW)
            .a11y_value(model.written());
        let line = row()
            .dir(self.direction())
            .w_full()
            .center_y()
            .gap(SPACE.stack)
            .child(preview)
            .child(field);
        let root = col().w_full().gap(SPACE.inline).child(line);
        if !model.invalid {
            return root;
        }
        root.child(
            label(INVALID, TYPE.small, t.error)
                .key(error)
                .live_region(LiveRegion::Polite),
        )
    }

    fn presets<S: 'static>(
        &self,
        model: &Model,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let t = &self.theme;
        let side = t.metrics.color_picker.swatch;
        let status = if self.rules.disabled {
            Status::Disabled
        } else {
            Status::Enabled
        };
        let chosen = |color: &Color| color.looks_like(model.color);
        let at = self.swatches.iter().position(|(_, color)| chosen(color));
        let items = self.swatches.iter().enumerate().map(|(n, (name, color))| {
            let key = format!("{}-swatch-{n}", model.key);
            let radius = t.radii.sm;
            let selected = at == Some(n);
            let mut face = self.chip(*color, radius).size(side, side).center();
            if selected {
                let check = icon(&icons::CHECK, side - SPACE.stack);
                face = face.child(check.color(ink(mark_on(*color))).a11y_hidden());
            }
            // A clipped chip would cut its own ring.
            let halo = cover(el()).radius(radius).focus_ring_for(
                key.as_str(),
                FOCUS.width,
                FOCUS.offset,
                t.focus,
            );
            let mut item = row()
                .key(key)
                .label(*name)
                .size(side, side)
                .no_focus_ring()
                .child(face)
                .child(halo);
            if self.rules.disabled {
                item = item.disabled(true).opacity(DISABLED);
            }
            let (event, send) = (self.event(Kind::Pick(*color)), send.clone());
            radio::bind(item, selected, status, move |s: &mut S, tx| {
                send(s, event.clone(), tx);
            })
        });
        radio::group(
            row()
                .key(format!("{}-presets", model.key))
                .dir(self.direction())
                .w_full()
                .flex_wrap()
                .gap(SPACE.inline)
                .label(PRESETS)
                .children(items),
        )
    }
}

fn ink(color: Color) -> Ink {
    Ink::srgb(color.to_packed()).alpha(color.alpha())
}

/// White or black, whichever shows better on the color over a light pattern.
fn mark_on(color: Color) -> Color {
    let alpha = color.alpha();
    let seen = color.to_rgb().map(|part| part * alpha + 1.0 - alpha);
    let seen = Color::rgb(seen);
    if seen.contrast(Color::WHITE) > seen.contrast(Color::BLACK) {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

fn cover(layer: El) -> El {
    layer.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// Enough stops to keep the steps between them even.
fn blend(color: impl Fn(f32) -> Ink) -> Vec<(f32, Ink)> {
    (0..=12_u8)
        .map(|step| {
            let at = f32::from(step) / 12.0;
            (at, color(at))
        })
        .collect()
}
