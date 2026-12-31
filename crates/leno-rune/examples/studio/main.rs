mod background;
#[cfg(test)]
mod tests;

use background::{Background, COLORS, PATTERNS};
use leno_rune::{
    button,
    dropdown::{Dropdown, Row},
    popover, radio, separator,
    slider::{self, Slider, Steps},
    switch,
};
use rune::{Align, AppSpec, Color, Cx, El, Pixels, Side, TextStyle, Tx, col, el, row, text};

const SIZE: (f32, f32) = (800.0, 514.0);
const INK: u32 = 0x23_24_22;
const MUTED: u32 = 0x64_65_62;
const LINE: u32 = 0xe1_e1_dc;
const ACCENT: u32 = 0x35_4d_96;
const BUTTON: u32 = 0xf2_f2_ee;
const WIDTH: f32 = 302.0;
const DENSITIES: [u32; 7] = [24, 30, 36, 40, 48, 60, 72];

struct State {
    menu: Dropdown,
    help: popover::Popup,
    density: Slider,
    background: Background,
    image: Pixels,
}

impl State {
    fn new() -> Self {
        let background = Background {
            pattern: 0,
            color: 0,
            density: DENSITIES[4],
            inverted: false,
        };
        Self {
            menu: Dropdown::new("pattern", PATTERNS.map(Row::item).into()).placement(
                Side::Bottom,
                Align::Start,
                5.0,
            ),
            help: popover::new("help").placement(Side::Bottom, Align::End, 8.0),
            density: Slider::new("density", Steps::new(0.0, 6.0, 1.0), [4.0]),
            background,
            image: background.render(),
        }
    }

    fn change(&mut self, edit: impl FnOnce(&mut Background)) {
        let old = self.background;
        edit(&mut self.background);
        if self.background != old {
            self.image = self.background.render();
        }
    }

    fn set_density(&mut self, event: slider::Event, tx: &mut Tx) {
        self.density.on(event, tx);
        let step = self.density.values[0];
        let position = (0_u8..=6)
            .find(|&i| (f32::from(i) - step).abs() < 0.5)
            .unwrap_or(4);
        self.change(|s| s.density = DENSITIES[usize::from(position)]);
    }

    fn help(&mut self) -> &mut popover::Popup {
        &mut self.help
    }
}

fn label(value: impl Into<String>, size: f32, weight: f32, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(size, weight))
        .color(Color::srgb(color))
}

fn control(element: El) -> El {
    element
        .focus_ring(2.0, 2.0, Color::srgb(ACCENT))
        .press(Color::srgb(0x80_80_80).alpha(0.16))
}

fn rule() -> El {
    separator::decorative(el().w_full().h(1.0).fill(Color::srgb(LINE)))
}

fn panel() -> El {
    col()
        .fill(Color::WHITE)
        .border(1.0, Color::srgb(LINE))
        .radius(12.0)
        .shadow(6.0, 24.0, Color::BLACK.alpha(0.15))
}

fn header(s: &State) -> El {
    let mut mark = col().gap(2.0);
    for i in 0..3 {
        let mut line = row().gap(2.0);
        for j in 0..3 {
            line = line.child(el().size(6.0, 6.0).radius(1.5).fill(Color::srgb(
                if (i + j) % 2 == 0 { ACCENT } else { 0xab_b7_da },
            )));
        }
        mark = mark.child(line);
    }
    let about = control(
        row()
            .h(30.0)
            .px(12.0)
            .radius(16.0)
            .fill(Color::srgb(BUTTON))
            .center()
            .child(label("How it works", 13.0, 550.0, INK)),
    );
    let mut bar = row()
        .w_full()
        .h(72.0)
        .px(32.0)
        .gap(13.0)
        .center_y()
        .child(mark.a11y_hidden())
        .child(label("Leno", 22.0, 720.0, INK))
        .child(separator::vertical(
            el().size(1.0, 18.0).fill(Color::srgb(LINE)),
        ))
        .child(label("Background editor", 15.0, 500.0, MUTED).grow(1.0))
        .child(s.help.trigger(about, State::help));
    if s.help.is_open() {
        let copy = label(
            "Choose a pattern and color. Adjust the density to change the spacing, or invert the colors.",
            14.0,
            420.0,
            MUTED,
        )
        .key("help-copy")
        .w_full()
        .min_w(0.0)
        .wrap();
        let close = control(
            row()
                .h(32.0)
                .center()
                .radius(8.0)
                .fill(Color::srgb(BUTTON))
                .child(label("Got it", 14.0, 550.0, INK)),
        );
        let body = panel()
            .w(280.0)
            .padding(18.0)
            .gap(12.0)
            .label("How it works")
            .child(label("Background preview", 16.0, 650.0, INK))
            .child(copy)
            .child(s.help.close_button(close, State::help));
        bar = bar.child(s.help.surface(body, State::help));
    }
    bar
}

fn pattern(s: &State) -> El {
    let current = PATTERNS[s.background.pattern];
    let trigger = control(
        row()
            .size(WIDTH, 42.0)
            .px(13.0)
            .center_y()
            .label(format!("Pattern, {current}"))
            .border(1.0, Color::srgb(0xd2_d3_ce))
            .radius(9.0)
            .hover_fill(Color::srgb(BUTTON))
            .child(label(current, 15.0, 500.0, INK).grow(1.0))
            .child(label("⌄", 18.0, 550.0, MUTED)),
    );
    s.menu.view(
        trigger,
        |_| panel().padding(5.0).w(WIDTH),
        |item, active| {
            let mut line = row()
                .w_full()
                .h(34.0)
                .px(9.0)
                .center_y()
                .radius(6.0)
                .child(label(&item.label, 14.0, 500.0, INK).grow(1.0));
            if item.label == current {
                line = line.child(label("✓", 14.0, 600.0, ACCENT));
            }
            if active {
                line = line.fill(Color::srgb(BUTTON));
            }
            line
        },
        |state: &mut State| &mut state.menu,
        |state, path, _| state.change(|background| background.pattern = path[0]),
    )
}

fn color(s: &State) -> El {
    let mut group = radio::group(row().label("Color").gap(10.0));
    for (i, (name, rgb)) in COLORS.iter().copied().enumerate() {
        let selected = s.background.color == i;
        let mut ring = row()
            .size(42.0, 42.0)
            .center()
            .radius(21.0)
            .key(format!("color-{i}"))
            .label(name)
            .child(
                el().key(format!("color-dot-{i}"))
                    .size(32.0, 32.0)
                    .radius(16.0)
                    .fill(Color::srgb(rgb)),
            );
        if selected {
            ring = ring.border(2.0, Color::srgb(rgb));
        }
        group = group.child(radio::item(
            control(ring),
            selected,
            move |state: &mut State, _| state.change(|background| background.color = i),
        ));
    }
    group
}

fn density(s: &State) -> El {
    let slider = &s.density;
    let x = slider.fraction(0).unwrap_or_default() * WIDTH;
    let bar = el()
        .absolute(0.0, 11.0)
        .size(WIDTH, 5.0)
        .radius(3.0)
        .fill(Color::srgb(LINE))
        .child(el().size(x, 5.0).radius(3.0).fill(Color::srgb(ACCENT)));
    let thumb = slider::thumb(
        control(
            el().absolute(x - 9.0, 4.0)
                .size(18.0, 18.0)
                .radius(9.0)
                .fill(Color::WHITE)
                .border(3.0, Color::srgb(ACCENT))
                .label("Pattern density")
                .a11y_value(s.background.density.to_string()),
        ),
        slider,
        0,
        State::set_density,
    );
    slider::control(
        row().size(WIDTH, 26.0).child(bar).child(thumb),
        slider,
        State::set_density,
    )
}

fn invert_colors(s: &State) -> El {
    let on = s.background.inverted;
    let track = row()
        .key("inverted")
        .label("Invert colors")
        .size(40.0, 24.0)
        .radius(12.0)
        .fill(Color::srgb(if on { ACCENT } else { 0xbd_bf_bc }))
        .child(
            el().size(18.0, 18.0)
                .radius(9.0)
                .fill(Color::WHITE)
                .absolute(if on { 19.0 } else { 3.0 }, 3.0),
        );
    row()
        .center_y()
        .child(label("Invert colors", 14.0, 550.0, INK).grow(1.0))
        .child(switch::switch(
            control(track),
            on,
            |state: &mut State, value, _| {
                state.change(|background| background.inverted = value);
            },
        ))
}

fn field(title: &str, value: &str, content: El) -> El {
    col()
        .gap(9.0)
        .child(
            row()
                .center_y()
                .child(label(title, 14.0, 550.0, INK).grow(1.0))
                .child(label(value, 14.0, 450.0, MUTED)),
        )
        .child(content)
}

fn controls(s: &State) -> El {
    let reset = button::button(
        control(
            row()
                .key("reset")
                .center()
                .size(92.0, 40.0)
                .fill(Color::srgb(BUTTON))
                .radius(9.0)
                .child(label("Reset", 14.0, 550.0, INK)),
        ),
        |state: &mut State, _| *state = State::new(),
    );
    let next = button::button(
        control(
            row()
                .key("next")
                .center()
                .size(198.0, 40.0)
                .fill(Color::srgb(INK))
                .radius(9.0)
                .child(label("Next variation", 14.0, 550.0, 0xff_ff_ff)),
        ),
        |state: &mut State, _| {
            state.change(|background| {
                background.pattern = (background.pattern + 1) % PATTERNS.len();
                background.color = (background.color + 1) % COLORS.len();
            });
        },
    );
    col()
        .w(WIDTH)
        .h(374.0)
        .justify_between()
        .child(field("Pattern", "", pattern(s)))
        .child(field("Color", COLORS[s.background.color].0, color(s)))
        .child(field(
            "Pattern density",
            &s.background.density.to_string(),
            density(s),
        ))
        .child(invert_colors(s))
        .child(rule())
        .child(row().gap(12.0).child(reset).child(next))
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let preview = el()
        .size(380.0, 380.0)
        .key("sample")
        .role("image")
        .radius(14.0)
        .label(format!(
            "{} in {}",
            PATTERNS[s.background.pattern], COLORS[s.background.color].0
        ))
        .pixels(&s.image);
    leno_rune::overlay::root(
        col()
            .w_full()
            .h_full()
            .fill(Color::WHITE)
            .child(header(s))
            .child(rule())
            .child(
                row()
                    .grow(1.0)
                    .w_full()
                    .center()
                    .gap(48.0)
                    .child(preview)
                    .child(controls(s)),
            ),
    )
}

fn main() {
    rune::run(AppSpec {
        min_size: Some(SIZE),
        ..AppSpec::new("Leno · Background editor", SIZE, State::new, view)
    });
}
