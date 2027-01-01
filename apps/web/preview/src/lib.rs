mod choices;
mod dates;
mod diagram;
mod disclosures;
mod display;
mod feedback;
mod fields;
mod inputs;
mod journey;
mod lists;
mod moves;
#[path = "../../moving.rs"]
mod moving;
mod overlays;
mod panels;
mod plans;
#[path = "../../samples.rs"]
mod samples;
mod select;
mod values;
mod workspace;

use leno_rune_ui as ui;
use leno_rune_ui::{ButtonKind, ButtonSize, TabVariant, Theme, accordion::Input, calendar, theme};
use rune::{Cx, El, col};
use std::cell::Cell;

enum Change {
    AutoSave(bool),
    Mode(String),
    Question(String),
    Range(String),
    Recovery(bool),
    Step,
    Tab(String),
}

pub struct State {
    pending: Option<(Change, f64)>,
    demo: &'static str,
    render: fn(&Self) -> El,
    pub choices: choices::Choices,
    pub panels: panels::Panels,
    pub feedback: feedback::Feedback,
    pub disclosures: disclosures::Panels,
    pub cities: leno_rune_ui::scroll_area::Model,
    role: leno_rune_ui::select::Model,
    selected: &'static str,
    pub fields: fields::Fields,
    pub inputs: inputs::Inputs,
    pub journey: journey::Journey,
    pub lists: lists::Lists,
    pub overlays: overlays::Overlays,
    pub values: values::Values,
    pub workspace: workspace::Workspace,
    pub dates: dates::Dates,
    /// The width and height of the stage, for demos that need to know.
    pub stage: Cell<(f32, f32)>,
    pub plans: plans::Plans,
    pub moves: moves::Moves,
    pub diagram: diagram::Diagram,
    pub theme: Theme,
    pub disabled: bool,
    options: samples::Options,
}

type Demo = (&'static str, fn(&State) -> El);

const DEMOS: &[Demo] = &[
    ("dropdown", panels::dropdown),
    ("popover", panels::popover),
    ("tooltip", panels::tooltip),
    ("dialog", panels::dialog),
    ("alert-dialog", panels::alert_dialog),
    ("button", choices::button),
    ("button-group", choices::button_group),
    ("checkbox", choices::checkbox),
    ("radio", choices::radio),
    ("switch", choices::switch),
    ("slider", fields::slider),
    ("input", fields::input),
    ("textarea", fields::textarea),
    ("field", fields::field),
    ("tabs", fields::tabs),
    ("select", select::select),
    ("progress", feedback::progress),
    ("toast", feedback::toast),
    ("separator", display::separator),
    ("badge", display::badge),
    ("kbd", display::kbd),
    ("spinner", display::spinner),
    ("skeleton", display::skeleton),
    ("avatar", display::avatar),
    ("meter", display::meter),
    ("collapsible", disclosures::collapsible),
    ("accordion", disclosures::accordion),
    ("toggle", choices::toggle),
    ("segmented-control", choices::segmented_control),
    ("scroll-area", display::scroll_area),
    ("password-input", inputs::password_input),
    ("number-input", inputs::number_input),
    ("otp-input", inputs::otp_input),
    ("listbox", lists::listbox),
    ("combobox", lists::combobox),
    ("autocomplete", lists::autocomplete),
    ("command", lists::command),
    ("hover-card", overlays::hover_card),
    ("drawer", overlays::drawer),
    ("context-menu", overlays::context_menu),
    ("menubar", overlays::menubar),
    ("toolbar", workspace::toolbar),
    ("resizable", workspace::resizable),
    ("tree", workspace::tree),
    ("table", workspace::table),
    ("calendar", dates::calendar),
    ("date-picker", dates::date_picker),
    ("date-input", dates::date_input),
    ("time-input", dates::time_input),
    ("wheel-picker", dates::wheel_picker),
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

impl State {
    fn new((demo, render): Demo) -> Self {
        Self {
            pending: None,
            demo,
            render,
            choices: choices::Choices::default(),
            panels: panels::Panels::default(),
            feedback: feedback::Feedback::default(),
            disclosures: disclosures::Panels::default(),
            cities: leno_rune_ui::scroll_area::Model::new(),
            role: leno_rune_ui::select::Model::default(),
            selected: samples::ROLES[0],
            fields: fields::Fields::default(),
            inputs: inputs::Inputs::default(),
            journey: journey::Journey::default(),
            lists: lists::Lists::default(),
            overlays: overlays::Overlays::default(),
            values: values::Values::default(),
            workspace: workspace::Workspace::default(),
            dates: dates::Dates::default(),
            stage: Cell::default(),
            plans: plans::Plans::default(),
            moves: moves::Moves::default(),
            diagram: diagram::Diagram::default(),
            theme: theme(false),
            disabled: false,
            options: samples::Options::default(),
        }
    }

    fn queue(&mut self, change: Change, tx: &mut rune::Tx) {
        self.pending = Some((change, tx.clock()));
        tx.wake_after(std::time::Duration::ZERO);
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    fn configure(
        &mut self,
        demo: Demo,
        dark: bool,
        compact: bool,
        disabled: bool,
        options: u32,
        tx: &mut rune::Tx,
    ) {
        if demo.0 != self.demo {
            *self = Self::new(demo);
        } else if disabled && !self.disabled {
            self.pending = None;
            self.panels.dismiss(tx);
            self.lists.dismiss(tx);
            self.overlays.dismiss(tx);
            for menu in [&mut self.role, &mut self.fields.access] {
                menu.close(leno_rune::Reason::Disabled);
            }
        }
        self.dates.set_disabled(disabled, tx);
        self.theme = samples::preview_theme(dark, compact, options);
        self.disabled = disabled;
        self.options = samples::Options::from_bits(options);
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new(DEMOS[0])
    }
}

pub fn poll(s: &mut State, now: f64, tx: &mut rune::Tx) -> bool {
    let changed = s.panels.hint.poll(tx)
        | s.overlays.card.poll(tx)
        | s.feedback.poll(now, tx)
        | s.dates.poll(tx)
        | s.plans.board.poll(tx)
        | s.moves.swipes.poll(tx);
    let Some((change, _)) = s.pending.take_if(|(_, queued)| now > *queued) else {
        return changed;
    };
    tx.animated();
    match change {
        Change::AutoSave(on) => s.choices.paused = !on,
        Change::Mode(mode) => s.dates.set_mode(mode),
        Change::Question(key) => {
            s.disclosures.questions.on(&key, Input::Toggle);
        }
        Change::Range(key) => s.choices.range = key,
        Change::Recovery(open) => s.disclosures.recovery = open,
        Change::Step => s.feedback.advance(),
        Change::Tab(key) => s.fields.tab = key,
    }
    true
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.stage.set(cx.window_size());
    leno_rune::overlay::root(
        col()
            .w_full()
            .h_full()
            .center()
            .fill(s.theme.bg)
            .key(format!("stage-{}", s.demo))
            .child((s.render)(s))
            .child(feedback::toaster(s)),
    )
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{DEMOS, State, view};
    use rune::{App, AppHandle, AppSpec, CpuFirst};
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct Preview {
        handle: AppHandle<State>,
    }

    #[wasm_bindgen]
    impl Preview {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Result<Preview, JsValue> {
            let mut spec = AppSpec::new("Leno", (640.0, 288.0), State::default, view);
            spec.poll = Some(super::poll);
            let app = App::new(spec)
                .canvas_id("rune-preview")
                .cpu_first(CpuFirst::Only)
                .preserve_host_focus(true)
                .on_key_capture(|s, key, tx| {
                    (s.demo == "command" && !s.disabled && s.lists.shortcut(key, tx))
                        || s.feedback.toasts.jump(key, tx)
                });
            let handle = app.handle();
            app.try_run().map_err(|e| JsValue::from_str(&e))?;
            Ok(Self { handle })
        }

        pub fn reset(&self) {
            self.handle.update(|state, _| {
                *state = State {
                    theme: state.theme,
                    disabled: state.disabled,
                    ..State::new((state.demo, state.render))
                };
            });
        }

        pub fn configure(
            &self,
            slug: &str,
            dark: bool,
            compact: bool,
            disabled: bool,
            options: u32,
        ) -> Result<(), JsValue> {
            let demo = DEMOS
                .iter()
                .copied()
                .find(|(id, _)| *id == slug)
                .ok_or_else(|| JsValue::from_str("Unknown Leno component"))?;
            self.handle.update(move |state, tx| {
                state.configure(demo, dark, compact, disabled, options, tx);
            });
            Ok(())
        }
    }
}

#[cfg(test)]
fn runtime(slug: &str) -> rune::Runtime<State> {
    runtime_at_width(slug, 640.)
}

#[cfg(test)]
fn runtime_at_width(slug: &str, width: f32) -> rune::Runtime<State> {
    let demo = DEMOS.iter().copied().find(|(id, _)| *id == slug).unwrap();
    let mut rt = rune::Runtime::new(State::new(demo), view, (width, 288.), rune::Env::default());
    rt.poll = Some(poll);
    rt.frame(0.);
    rt
}

#[test]
fn every_preview_mounts_at_mobile_width_and_accepts_site_settings() {
    let mut rt = rune::Runtime::new(State::default(), view, (264., 288.), rune::Env::default());
    for &demo in DEMOS {
        for enabled in [true, false] {
            rt.update(move |s, tx| s.configure(demo, enabled, enabled, !enabled, 0, tx));
            rt.frame(0.1);
            assert_eq!(rt.state.demo, demo.0);
            assert_eq!(rt.state.disabled, !enabled);
            assert_eq!(rt.portal_warnings(), Vec::<String>::new());
        }
    }
}
