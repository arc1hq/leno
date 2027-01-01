//! Months of days to pick from, with one Tab stop. Keep a [`Calendar`] in the
//! view. It holds the months on show, the focused day and a half-picked range.
//! The app holds the [`Value`]. [`Calendar::layout`] gives the parts of one
//! render, to bind to elements of any look.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, Div, EntityId, FocusHandle, KeyDownEvent, Keystroke, Role, SharedString, Stateful, Window,
    accesskit::Live, div, prelude::*,
};
pub use leno::{
    Status,
    behavior::grid::Way,
    pattern::calendar::{Access, Day, Mark, MonthOption, Rules, Turn, Value, week_number},
    util::date::{Date, DateRange, ENGLISH, Month, Names, Part, Weekday, Weeks},
};
use leno::{
    behavior::roving::{Arrow, Key, KeyEvent, Modifiers},
    pattern::calendar::{Calendar as Core, Input},
};

use crate::{
    choices,
    held::{is_held, released},
};

/// What people did in a calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Another value, to take or to leave. The calendar shows the value of the
    /// next render.
    Change(Value),
    /// The months turned, and this is the first of them.
    Turned(Month),
    /// A day or a whole range was picked, maybe the one that already was. A popup
    /// can close.
    Picked,
}

pub type Handler = Rc<dyn Fn(&Event, &mut Window, &mut App)>;

/// The calendar for one render.
#[derive(Clone)]
pub struct Options {
    pub id: SharedString,
    pub name: SharedString,
    pub rules: Rules<'static>,
    /// Days that cannot be picked, for a check that owns what it needs. It adds to
    /// [`Rules::unavailable`].
    pub unavailable: Option<Rc<dyn Fn(Date) -> bool>>,
    pub names: &'static Names,
    /// Swap Left and Right. Lay the days out from the right as well.
    pub rtl: bool,
    pub on: Handler,
}

/// What the app asked for. It needs the rules, so it waits for the next render.
#[derive(Clone, Copy)]
enum Ask {
    Restart,
    /// Start over, and then show this day.
    RestartOn(Date),
    Show(Month),
    Reveal(Date),
}

struct State {
    focus: FocusHandle,
    core: RefCell<Option<Core>>,
    asked: Cell<Option<Ask>>,
    /// Words about a value that the app has not taken yet.
    waiting: RefCell<Option<(Value, String)>>,
    said: RefCell<Option<(u64, SharedString)>>,
}

/// A clonable handle to the months on show and the focused day.
#[derive(Clone)]
pub struct Calendar(Rc<State>);

impl Calendar {
    /// It opens on the month of the selection, or else on today's.
    pub fn new(cx: &App) -> Self {
        Self(Rc::new(State {
            focus: cx.focus_handle().tab_stop(true),
            core: RefCell::default(),
            asked: Cell::default(),
            waiting: RefCell::default(),
            said: RefCell::default(),
        }))
    }

    /// The first month on show, once the calendar was drawn.
    pub fn month(&self) -> Option<Month> {
        self.0.core.borrow().as_ref().map(Core::month)
    }

    /// The start of a range that waits for its end.
    pub fn range_start(&self) -> Option<Date> {
        self.0.core.borrow().as_ref().and_then(Core::range_start)
    }

    /// Show a month. Request a new frame after it.
    pub fn show(&self, month: Month) {
        self.0.asked.set(Some(Ask::Show(month)));
    }

    /// Show a day that was typed or set elsewhere, and let Tab and the arrow keys
    /// start there. Request a new frame after it.
    pub fn reveal(&self, date: Date) {
        self.0.asked.set(Some(match self.0.asked.get() {
            Some(Ask::Restart | Ask::RestartOn(_)) => Ask::RestartOn(date),
            Some(Ask::Show(_) | Ask::Reveal(_)) | None => Ask::Reveal(date),
        }));
    }

    /// Start over on the selection for a popup that opens, without a half-picked
    /// range. A [`reveal`](Self::reveal) after it shows another day. Request a new frame after it.
    pub fn restart(&self) {
        self.0.asked.set(Some(Ask::Restart));
    }

    /// Whether the days have focus and the keyboard was used last.
    pub fn is_focus_visible(&self, window: &Window) -> bool {
        window.last_input_was_keyboard() && self.0.focus.is_focused(window)
    }

    /// Take the app's value and lay the months out.
    pub fn layout(
        &self,
        value: &Value,
        options: Options,
        window: &mut Window,
        cx: &mut App,
    ) -> Parts {
        let state = &self.0;
        let bound = Bound {
            calendar: self.clone(),
            options,
            page: window.current_view(),
        };
        let pages = bound.with(|check| {
            let rules = &bound.rules(check);
            let mut core = state.core.borrow_mut();
            let core = core.get_or_insert_with(|| Core::new(value.clone(), rules));
            core.set_value(value.clone());
            let asked = state.asked.take();
            if let Some(Ask::Restart | Ask::RestartOn(_)) = asked {
                core.restart(rules);
                state.waiting.take();
                state.said.take();
            }
            match asked {
                Some(Ask::Show(month)) => core.set_month(month),
                Some(Ask::Reveal(date) | Ask::RestartOn(date)) => core.reveal(date, rules),
                Some(Ask::Restart) | None => {}
            }
            let page = |month| Page {
                month,
                weeks: core.weeks(month, rules),
            };
            core.shown(rules).into_iter().map(page).collect()
        });
        if let Some((waited, words)) = state.waiting.take()
            && waited == *value
        {
            self.say(words);
        }
        if bound.options.rules.status == Status::Disabled && state.focus.is_focused(window) {
            window.blur(cx);
        }
        Parts {
            bound: Rc::new(bound),
            pages,
        }
    }

    fn say(&self, words: String) {
        let mut said = self.0.said.borrow_mut();
        let serial = said.as_ref().map_or(0, |(serial, _)| serial + 1);
        *said = Some((serial, words.into()));
    }
}

impl gpui::Focusable for Calendar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }
}

/// One of the months side by side. An empty place in a week has nothing to draw
/// but keeps its room.
#[derive(Clone, Debug)]
pub struct Page {
    pub month: Month,
    pub weeks: Vec<[Option<Day>; 7]>,
}

struct Bound {
    calendar: Calendar,
    options: Options,
    page: EntityId,
}

impl Bound {
    /// Run `f` with both checks for unavailable days as one.
    fn with<R>(&self, f: impl FnOnce(&dyn Fn(Date) -> bool) -> R) -> R {
        let options = &self.options;
        let own = options.unavailable.as_ref();
        f(&|date| (options.rules.unavailable)(date) || own.is_some_and(|taken| taken(date)))
    }

    fn rules<'a>(&self, unavailable: &'a dyn Fn(Date) -> bool) -> Rules<'a> {
        Rules {
            unavailable,
            ..self.options.rules
        }
    }

    /// Ask the core something. It is there from the first layout on.
    fn ask<R: Default>(&self, f: impl FnOnce(&Core, &Rules<'_>) -> R) -> R {
        let core = self.calendar.0.core.borrow();
        let ask = |core| self.with(|check| f(core, &self.rules(check)));
        core.as_ref().map_or_default(ask)
    }

    /// Returns whether the calendar used the input.
    fn on(&self, input: Input, window: &mut Window, cx: &mut App) -> bool {
        let state = &self.calendar.0;
        let names = self.options.names;
        let done = self.with(|check| {
            let rules = &self.rules(check);
            let mut core = state.core.borrow_mut();
            let core = core.as_mut()?;
            let outcome = core.on(input, rules);
            let words = core.announcement(&outcome, rules, names);
            Some((outcome, words, core.value().clone()))
        });
        let Some((outcome, words, value)) = done.filter(|(outcome, ..)| outcome.handled) else {
            return false;
        };
        match words {
            Some(words) if outcome.changed => {
                state.waiting.replace(Some((value.clone(), words)));
            }
            Some(words) => self.calendar.say(words),
            None => {}
        }
        cx.notify(self.page);
        let on = &self.options.on;
        if outcome.changed {
            on(&Event::Change(value), window, cx);
        }
        if let Some(month) = outcome.month {
            on(&Event::Turned(month), window, cx);
        }
        if outcome.picked {
            on(&Event::Picked, window, cx);
        }
        true
    }

    /// Returns whether the key did something here.
    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        let stroke = &event.keystroke;
        if matches!(stroke.key.as_str(), "enter" | "space") && !stroke.modifiers.modified() {
            if !event.is_held {
                self.on(Input::Pick, window, cx);
            }
            return true;
        }
        translate(stroke, self.options.rtl)
            .is_some_and(|event| self.on(Input::Key(event), window, cx))
    }
}

/// The parts of one render, to bind to elements. Each takes the element with its
/// look and content, and gives it an ID. Put the weeks of every month inside one
/// [`grid`](Self::grid), and all of it inside [`root`](Self::root).
#[derive(Clone)]
pub struct Parts {
    bound: Rc<Bound>,
    pages: Vec<Page>,
}

impl Parts {
    /// The months to draw, side by side.
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    fn named(&self, element: Div, part: &str) -> Stateful<Div> {
        let key = format!("{}:{part}", self.bound.options.id);
        element
            .id(SharedString::from(part.to_owned()))
            .debug_selector(move || key)
    }

    /// Bind the element around everything. Escape gives up a half-picked range
    /// from anywhere in it.
    pub fn root(&self, element: Div) -> Stateful<Div> {
        let options = &self.bound.options;
        let id = options.id.clone();
        let element = element
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .role(Role::Group)
            .aria_label(options.name.clone())
            .children(self.voice());
        let bound = self.bound.clone();
        released(element).on_key_down(move |event, window, cx| {
            let stroke = &event.keystroke;
            if window.default_prevented() || stroke.key != "escape" || stroke.modifiers.modified() {
                return;
            }
            if bound.calendar.range_start().is_some() && !is_held(event, cx) {
                bound.on(Input::Escape, window, cx);
                window.prevent_default();
                cx.stop_propagation();
            }
        })
    }

    /// A node that a screen reader speaks when it appears.
    fn voice(&self) -> Option<Stateful<Div>> {
        let (serial, words) = self.bound.calendar.0.said.borrow().clone()?;
        let node = div()
            .id(("announcement", serial))
            .absolute()
            .size_0()
            .role(Role::Status)
            .aria_label(words.clone())
            .aria_value(words)
            .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite));
        Some(node)
    }

    /// The text above the months, such as "October 2026".
    pub fn heading(&self) -> String {
        let names = self.bound.options.names;
        self.bound.ask(|core, rules| core.heading(rules, names))
    }

    /// Bind the heading of one month.
    pub fn title(&self, element: Div, month: Month) -> Stateful<Div> {
        self.named(element, &format!("title-{month}"))
            .role(Role::Heading)
            .aria_level(2)
            .aria_label(self.bound.options.names.heading(month, month))
    }

    /// Whether the previous or next button does anything.
    pub fn can_turn(&self, way: Way) -> bool {
        self.bound.ask(|core, rules| core.can_turn(way, rules))
    }

    /// Bind the previous or next button. It keeps focus when there is nothing
    /// further.
    pub fn turn(&self, element: Div, way: Way) -> Stateful<Div> {
        let names = self.bound.options.names;
        let (part, name) = match way {
            Way::Back => ("previous", &names.previous_month),
            Way::Ahead => ("next", &names.next_month),
        };
        let element = self.named(element, part).aria_label(name.clone());
        let bound = self.bound.clone();
        choices::button(element, self.turn_status(way), move |_, window, cx| {
            bound.on(Input::Turn(way), window, cx);
        })
    }

    /// How to draw the previous or next button.
    pub fn turn_status(&self, way: Way) -> Status {
        if self.bound.options.rules.status == Status::Disabled {
            Status::Disabled
        } else if self.can_turn(way) {
            Status::Enabled
        } else {
            Status::Unavailable
        }
    }

    /// The twelve months to put in the place of a month on show, counted from 0.
    /// Pass one to [`show`](Self::show) with the same place.
    pub fn month_options(&self, at: u8) -> Vec<MonthOption> {
        self.bound.ask(|core, rules| core.month_options(at, rules))
    }

    /// The same month in the years from `min` to `max`, or in ten either side of
    /// the one on show.
    pub fn year_options(&self, at: u8) -> Vec<MonthOption> {
        self.bound.ask(|core, rules| core.year_options(at, rules))
    }

    /// Turn to a month that people chose, and announce it.
    pub fn show(&self, month: Month, at: u8, window: &mut Window, cx: &mut App) {
        self.bound.on(Input::Show { month, at }, window, cx);
    }

    /// Bind the element around the weeks of all months. It takes focus for the
    /// days, so a month can turn without moving it.
    pub fn grid(&self, element: Div) -> Stateful<Div> {
        let element = self
            .named(element, "grid")
            .role(Role::Grid)
            .aria_label(self.heading());
        let rules = &self.bound.options.rules;
        if rules.status == Status::Disabled {
            return element.aria_description("Disabled");
        }
        let element = if rules.status == Status::Enabled {
            element
        } else {
            element.aria_description("Read only")
        };
        let element = match self.bound.ask(|core, _| Some(core.value().clone())) {
            Some(Value::Multiple(_) | Value::Range(_)) => {
                element.a11y_synthetic_children(|tree| tree.parent_node().set_multiselectable())
            }
            Some(Value::Single(_)) | None => element,
        };
        let (keys, leave) = (self.bound.clone(), self.bound.clone());
        element
            .track_focus(&self.bound.calendar.0.focus)
            .on_key_down(move |event, window, cx| {
                if !window.default_prevented() && keys.key(event, window, cx) {
                    window.prevent_default();
                    cx.stop_propagation();
                }
            })
            .on_hover(move |inside, window, cx| {
                if !inside {
                    leave.on(Input::Hover(None), window, cx);
                }
            })
    }

    /// Bind the element around the weeks of one month, inside the grid.
    pub fn month(&self, element: Div, month: Month) -> Stateful<Div> {
        self.named(element, &month.to_string())
            .role(Role::RowGroup)
            .aria_label(self.bound.options.names.heading(month, month))
    }

    /// Bind the row of weekdays above a month.
    pub fn weekdays(&self, element: Div) -> Stateful<Div> {
        self.named(element, "weekdays").role(Role::Row)
    }

    /// Bind the heading of a column.
    pub fn weekday(&self, element: Div, weekday: Weekday) -> Stateful<Div> {
        element
            .id(("weekday", weekday.index()))
            .role(Role::ColumnHeader)
            .aria_label(self.bound.options.names.weekday(weekday).to_owned())
    }

    /// Bind the row at a place in [`Page::weeks`].
    pub fn week(&self, element: Div, row: usize) -> Stateful<Div> {
        element.id(("week", row)).role(Role::Row)
    }

    /// Bind the number before a week, from [`week_number`].
    pub fn number(&self, element: Div, number: u8) -> Stateful<Div> {
        element
            .id("number")
            .role(Role::RowHeader)
            .aria_label(self.bound.options.names.week(number))
    }

    /// Bind one day. Its name, its state and its presses come with it.
    pub fn day(&self, element: Div, day: &Day) -> Stateful<Div> {
        let date = day.date;
        let element = self
            .named(element, &date.to_string())
            .role(Role::GridCell)
            .aria_label(day.label(self.bound.options.names))
            .aria_selected(day.selected())
            .when(day.disabled(), |el| {
                el.a11y_synthetic_children(|tree| tree.parent_node().set_disabled())
            })
            .when(day.stop, Stateful::aria_active_descendant);
        if matches!(day.access, Access::OutOfBounds | Access::Disabled) {
            return element;
        }
        let (press, over) = (self.bound.clone(), self.bound.clone());
        element
            .on_click(move |_, window, cx| {
                press.calendar.0.focus.focus(window, cx);
                press.on(Input::Press(date), window, cx);
            })
            // A month that turns under a resting pointer previews nothing.
            .on_mouse_move(move |_, window, cx| {
                if over.calendar.range_start().is_some() {
                    over.on(Input::Hover(Some(date)), window, cx);
                }
            })
    }

    /// Whether to draw the focus ring on a day.
    pub fn is_lit(&self, day: &Day, window: &Window) -> bool {
        day.stop && self.bound.calendar.is_focus_visible(window)
    }
}

fn translate(stroke: &Keystroke, rtl: bool) -> Option<KeyEvent> {
    let key = match stroke.key.as_str() {
        "up" => Key::Arrow(Arrow::Up),
        "down" => Key::Arrow(Arrow::Down),
        "left" => Key::Arrow(Arrow::Left),
        "right" => Key::Arrow(Arrow::Right),
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        _ => return None,
    };
    let mods = stroke.modifiers;
    Some(KeyEvent {
        modifiers: Modifiers {
            command: mods.control || mods.platform,
            shift: mods.shift,
            alt: mods.alt || mods.function,
        },
        rtl,
        ..KeyEvent::new(key)
    })
}
