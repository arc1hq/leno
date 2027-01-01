//! Months of days to pick from, with one Tab stop. Keep a [`Model`] in the app. Build
//! the same [`Options`] to draw it with [`Parts`] and to pass it each [`Input`].

pub use leno::{
    Status,
    behavior::grid::Way,
    pattern::calendar::{
        Access, Change, Day, Input, Mark, MonthOption, Outcome, Rules, Turn, Value, week_number,
    },
    util::date::{Date, DateRange, ENGLISH, Month, Names, Part, Weekday, Weeks},
};
use leno::{
    behavior::grid::{Arrow, Key as GridKey, KeyEvent as GridEvent},
    pattern::calendar::Calendar,
};
use rune::{Direction, El, Key, KeyEvent, LiveRegion, Tx};

use crate::{
    button,
    listbox::{marked, modifiers, plain, selected},
};

/// The calendar for one render or one input.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub id: &'a str,
    pub rules: Rules<'a>,
    pub names: &'a Names,
}

impl<'a> Options<'a> {
    /// English names. Replace [`names`](Self::names) for another language.
    pub fn new(id: &'a str, rules: Rules<'a>) -> Self {
        Self {
            id,
            rules,
            names: &ENGLISH,
        }
    }
}

/// The value, the months on show, the focused day and a half-picked range.
#[derive(Clone, Debug)]
pub struct Model(Calendar);

impl Model {
    /// It opens on the month of the selection, or else on today's.
    pub fn new(value: Value, rules: &Rules<'_>) -> Self {
        Self(Calendar::new(value, rules))
    }

    pub fn value(&self) -> &Value {
        self.0.value()
    }

    /// Replace the value. The months stay, so follow with [`reveal`](Self::reveal) to
    /// show it.
    pub fn set_value(&mut self, value: Value) {
        self.0.set_value(value);
    }

    /// The first month on show.
    pub fn month(&self) -> Month {
        self.0.month()
    }

    /// Show a month.
    pub fn show(&mut self, month: Month) {
        self.0.set_month(month);
    }

    /// Show a day that was typed or set elsewhere, and let Tab and the arrow keys
    /// start there.
    pub fn reveal(&mut self, date: Date, rules: &Rules<'_>) {
        self.0.reveal(date, rules);
    }

    /// Start over on the selection for a popup that opens, without a half-picked
    /// range.
    pub fn restart(&mut self, rules: &Rules<'_>) {
        self.0.restart(rules);
    }

    /// The start of a range that waits for its end.
    pub fn range_start(&self) -> Option<Date> {
        self.0.range_start()
    }

    pub fn on(&mut self, input: Input, options: &Options<'_>, tx: &mut Tx) -> Outcome {
        self.on_if(input, options, |_| true, tx)
    }

    /// Like [`on`](Self::on), for an app that refuses some values or months.
    pub fn on_if(
        &mut self,
        input: Input,
        options: &Options<'_>,
        accept: impl FnMut(Change<'_>) -> bool,
        tx: &mut Tx,
    ) -> Outcome {
        let rules = &options.rules;
        let outcome = self.0.on_if(input, rules, accept);
        if let Some(words) = self.0.announcement(&outcome, rules, options.names) {
            tx.announce(words, LiveRegion::Polite);
        }
        if outcome.handled {
            tx.instant();
        } else {
            tx.live_only();
        }
        outcome
    }

    /// What to draw.
    pub fn parts<'a>(&'a self, options: &'a Options<'a>) -> Parts<'a> {
        Parts {
            model: self,
            options,
        }
    }
}

/// The element that holds focus for the days.
pub fn grid_key(id: &str) -> String {
    format!("{id}-grid")
}

pub fn day_key(id: &str, date: Date) -> String {
    format!("{id}-day-{date}")
}

/// One of the months side by side. An empty place in a week has nothing to draw
/// but keeps its room.
#[derive(Clone, Debug)]
pub struct Page {
    pub month: Month,
    pub weeks: Vec<[Option<Day>; 7]>,
}

/// The parts to bind to elements. Each takes the element with its look and content.
/// Put the weeks of every month inside one [`grid`](Self::grid), and all of it inside
/// [`root`](Self::root). Pass every input to [`Model::on`] with the same options.
#[derive(Clone, Copy)]
pub struct Parts<'a> {
    model: &'a Model,
    options: &'a Options<'a>,
}

impl Parts<'_> {
    fn key(&self, part: &str) -> String {
        format!("{}-{part}", self.options.id)
    }

    /// The months to draw, side by side.
    pub fn pages(&self) -> Vec<Page> {
        let (core, rules) = (&self.model.0, &self.options.rules);
        let page = |month| Page {
            month,
            weeks: core.weeks(month, rules),
        };
        core.shown(rules).into_iter().map(page).collect()
    }

    /// Bind the element around everything, and name it. Escape gives up a half-picked
    /// range from anywhere in it.
    pub fn root<S: 'static>(
        &self,
        element: El,
        name: &str,
        send: impl Fn(&mut S, Input, &mut Tx) + 'static,
    ) -> El {
        let element = element.key(self.options.id).role("group").label(name);
        if self.model.range_start().is_none() {
            return element;
        }
        element.chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
            let escapes = event.key == Key::Escape && plain(event);
            if escapes && !tx.key_repeat() {
                send(s, Input::Escape, tx);
            }
            escapes
        })
    }

    /// The text above the months, such as "October 2026".
    pub fn heading(&self) -> String {
        self.model
            .0
            .heading(&self.options.rules, self.options.names)
    }

    /// Bind the heading of one month.
    pub fn title(&self, element: El, month: Month) -> El {
        element
            .key(self.key(&format!("title-{month}")))
            .role("heading")
            .level(2)
            .label(self.options.names.heading(month, month))
    }

    /// How to draw the previous or next button.
    pub fn turn_status(&self, way: Way) -> Status {
        if self.options.rules.status == Status::Disabled {
            Status::Disabled
        } else if self.model.0.can_turn(way, &self.options.rules) {
            Status::Enabled
        } else {
            Status::Unavailable
        }
    }

    /// Bind the previous or next button. It keeps focus when there is nothing
    /// further.
    pub fn turn<S: 'static>(
        &self,
        element: El,
        way: Way,
        send: impl Fn(&mut S, Input, &mut Tx) + 'static,
    ) -> El {
        let names = self.options.names;
        let (part, name) = match way {
            Way::Back => ("previous", &names.previous_month),
            Way::Ahead => ("next", &names.next_month),
        };
        let element = element.key(self.key(part)).label(name.as_ref());
        button::bind(element, self.turn_status(way), move |s, tx| {
            send(s, Input::Turn(way), tx);
        })
    }

    /// The twelve months to put in the place of a month on show, counted from 0. Send
    /// one with [`Input::Show`] and the same place.
    pub fn month_options(&self, at: u8) -> Vec<MonthOption> {
        self.model.0.month_options(at, &self.options.rules)
    }

    /// The same month in the years from `min` to `max`, or in ten either side of the
    /// one on show.
    pub fn year_options(&self, at: u8) -> Vec<MonthOption> {
        self.model.0.year_options(at, &self.options.rules)
    }

    /// Bind the element around the weeks of all months. It takes focus for the days,
    /// so a month can turn without moving it.
    pub fn grid<S: 'static>(
        &self,
        element: El,
        send: impl Fn(&mut S, Input, &mut Tx) + Clone + 'static,
    ) -> El {
        let Options { id, rules, .. } = self.options;
        let element = element
            .key(grid_key(id))
            .role("grid")
            .label(self.heading())
            .multiselectable(!matches!(self.model.value(), Value::Single(_)));
        if rules.status == Status::Disabled {
            return element.disabled(true);
        }
        let element = match self.model.0.stop(rules) {
            Some(date) => element.active_descendant(day_key(id, date)),
            None => element,
        };
        let leave = send.clone();
        element
            .read_only(rules.status != Status::Enabled)
            .focusable(true)
            .no_focus_ring()
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                let Some(input) = input(event, tx) else {
                    return false;
                };
                if input != Input::Pick || !tx.key_repeat() {
                    send(s, input, tx);
                }
                true
            })
            .on_hover_change(move |s: &mut S, inside, tx| {
                if inside {
                    tx.live_only();
                } else {
                    leave(s, Input::Hover(None), tx);
                }
            })
    }

    /// Bind the element around the weeks of one month, inside the grid.
    pub fn month(&self, element: El, month: Month) -> El {
        element
            .key(self.key(&month.to_string()))
            .role("rowgroup")
            .label(self.options.names.heading(month, month))
    }

    /// Bind the row of weekdays above a month.
    pub fn weekdays(&self, element: El) -> El {
        element.role("row")
    }

    /// Bind the heading of a column.
    pub fn weekday(&self, element: El, weekday: Weekday) -> El {
        element
            .role("columnheader")
            .label(self.options.names.weekday(weekday))
    }

    /// Bind the row of a week.
    pub fn week(&self, element: El) -> El {
        element.role("row")
    }

    /// Bind the number before a week, from [`week_number`].
    pub fn number(&self, element: El, number: u8) -> El {
        element
            .role("rowheader")
            .label(self.options.names.week(number))
    }

    /// Bind one day. Its name, its state and its presses come with it.
    pub fn day<S: 'static>(
        &self,
        element: El,
        day: &Day,
        send: impl Fn(&mut S, Input, &mut Tx) + Clone + 'static,
    ) -> El {
        let Options { id, names, .. } = self.options;
        let date = day.date;
        // The ends of a range have words already.
        let silent = matches!(day.mark, Mark::Selected | Mark::Middle);
        let element = element
            .key(day_key(id, date))
            .role("gridcell")
            .label(marked(day.label(names), silent, &names.selected))
            .focusable(false);
        let element = selected(element, day.selected());
        if matches!(day.access, Access::OutOfBounds | Access::Disabled) {
            // Not `disabled`, which would take focus from a popup around it.
            return element.aria_disabled(true);
        }
        let (grid, press) = (grid_key(id), send.clone());
        let element = element
            .aria_disabled(day.disabled())
            .aria_disabled_pressable(true)
            .on_press(move |s: &mut S, tx: &mut Tx| {
                tx.focus(grid.clone(), false);
                press(s, Input::Press(date), tx);
            });
        if self.model.range_start().is_none() {
            return element;
        }
        element.on_pointer_move_local(move |s: &mut S, point, tx| {
            if point.touch() {
                tx.live_only();
            } else {
                send(s, Input::Hover(Some(date)), tx);
            }
        })
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn input(event: &KeyEvent, tx: &Tx) -> Option<Input> {
    let key = match &event.key {
        Key::Enter if plain(event) => return Some(Input::Pick),
        Key::Text(text) if text == " " && plain(event) => return Some(Input::Pick),
        Key::Up => GridKey::Arrow(Arrow::Up),
        Key::Down => GridKey::Arrow(Arrow::Down),
        Key::Left => GridKey::Arrow(Arrow::Left),
        Key::Right => GridKey::Arrow(Arrow::Right),
        Key::Home => GridKey::Home,
        Key::End => GridKey::End,
        Key::PageUp => GridKey::PageUp,
        Key::PageDown => GridKey::PageDown,
        _ => return None,
    };
    let event = GridEvent {
        modifiers: modifiers(event.mods),
        rtl: tx.key_direction() == Direction::Rtl,
        ..GridEvent::new(key)
    };
    (!event.ignored()).then_some(Input::Key(event))
}
