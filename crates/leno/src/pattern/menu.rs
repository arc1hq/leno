// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#[cfg(test)]
mod tests;

use crate::behavior::collection::{Collection, Item};
use crate::behavior::hover::safe;
use crate::behavior::listbox::{self, Effect, Listbox, Reveal};
use crate::behavior::popup::{Popup, Reason};
use crate::{Ms, Point, Rect};

pub const OPEN_DELAY: Ms = Ms(100);
pub const REST_DELAY: Ms = Ms(250);
pub const UNDRAWN: Rect = [0.0; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Opened {
    #[default]
    Pointer,
    First,
    Last,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    Trigger(String),
    Point(Point),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Item,
    Checkbox,
    Radio,
    Submenu(Vec<Row>),
    Content { open: bool },
    Label,
    Separator,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub kind: Kind,
    pub enabled: bool,
    pub checked: bool,
    pub closes: bool,
}

impl Row {
    fn made(label: impl Into<String>, kind: Kind) -> Row {
        let closes = matches!(kind, Kind::Item);
        let enabled = !matches!(kind, Kind::Label | Kind::Separator);
        Row {
            label: label.into(),
            kind,
            enabled,
            checked: false,
            closes,
        }
    }

    pub fn item(label: impl Into<String>) -> Row {
        Row::made(label, Kind::Item)
    }

    pub fn checkbox(label: impl Into<String>, checked: bool) -> Row {
        Row::made(label, Kind::Checkbox).checked(checked)
    }

    pub fn radio(label: impl Into<String>, checked: bool) -> Row {
        Row::made(label, Kind::Radio).checked(checked)
    }

    pub fn submenu(label: impl Into<String>, rows: Vec<Row>) -> Row {
        Row::made(label, Kind::Submenu(rows))
    }

    pub fn content(label: impl Into<String>, open: bool) -> Row {
        Row::made(label, Kind::Content { open })
    }

    pub fn label(label: impl Into<String>) -> Row {
        Row::made(label, Kind::Label)
    }

    pub fn separator() -> Row {
        Row::made(String::new(), Kind::Separator)
    }

    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled && !matches!(self.kind, Kind::Label | Kind::Separator);
        self
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    #[must_use]
    pub fn close_on_click(mut self, closes: bool) -> Self {
        self.closes = closes;
        self
    }

    pub fn opens(&self) -> bool {
        match self.kind {
            Kind::Submenu(_) | Kind::Content { .. } => true,
            Kind::Item | Kind::Checkbox | Kind::Radio | Kind::Label | Kind::Separator => false,
        }
    }

    fn closes_on_press(&self) -> bool {
        self.closes && !self.opens()
    }
}

/// Toggle an enabled checkbox or select a radio within its contiguous group.
/// The path indexes rows from the root through any nested submenus.
pub fn accept(mut rows: &mut [Row], path: &[usize]) -> bool {
    let Some((&at, parents)) = path.split_last() else {
        return false;
    };

    for &index in parents {
        let Some(Row {
            enabled: true,
            kind: Kind::Submenu(inner),
            ..
        }) = rows.get_mut(index)
        else {
            return false;
        };
        rows = inner;
    }
    let Some(row) = rows.get_mut(at).filter(|row| row.enabled) else {
        return false;
    };
    match row.kind {
        Kind::Checkbox => row.checked = !row.checked,
        Kind::Radio => {
            let start = rows[..at]
                .iter()
                .rposition(|row| row.kind != Kind::Radio)
                .map_or(0, |i| i + 1);
            for (i, row) in rows
                .iter_mut()
                .enumerate()
                .skip(start)
                .take_while(|(_, row)| row.kind == Kind::Radio)
            {
                row.checked = i == at;
            }
        }
        Kind::Item | Kind::Content { .. } | Kind::Submenu(_) | Kind::Label | Kind::Separator => {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    List(usize, listbox::Input<usize>),
    Rest(usize, usize),
    Pointer(Point),
    Open,
    Back,
    Shut(usize),
    Highlight(Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Show {
        depth: usize,
        reveal: Reveal<usize>,
    },
    Open {
        depth: usize,
        at: usize,
        keyboard: bool,
    },
    Close {
        depth: usize,
    },
    Choose {
        depth: usize,
        at: usize,
        close: bool,
    },
}

#[derive(Clone, Copy, Debug)]
struct View<'a> {
    rows: &'a [Row],
    open: Option<usize>,
    submenu: Rect,
}

impl<'a> View<'a> {
    fn collection(&self) -> Collection<'a, usize> {
        collection(self.rows)
    }

    fn enabled(&self, at: usize) -> bool {
        self.rows.get(at).is_some_and(|row| row.enabled)
    }
}

pub fn collection(rows: &[Row]) -> Collection<'_, usize> {
    let mut result = Collection::new();
    let mut at = 0;
    for group in rows.chunk_by(|_, next| !matches!(next.kind, Kind::Label | Kind::Separator)) {
        result = result.group(group.iter().enumerate().map(|(offset, row)| {
            Item::new(at + offset)
                .label(row.label.as_str())
                .enabled(row.enabled)
        }));
        at += group.len();
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    List(listbox::Input<usize>),
    Rest(usize),
    Pointer(Point),
    Open,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Show(Reveal<usize>),
    Open(usize),
    Close,
    Choose(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoverTarget {
    Unknown,
    Outside,
    Row(usize),
}

#[derive(Clone, Debug, PartialEq)]
struct Level {
    start: Opened,
    list: Listbox<usize>,
    rested: Option<usize>,
    under: HoverTarget,
    exit: Option<Point>,
    pointer: Option<Point>,
}

impl Default for Level {
    fn default() -> Level {
        Level::opened(Opened::Pointer)
    }
}

impl Level {
    fn opened(how: Opened) -> Level {
        Level {
            start: how,
            list: Listbox::looping(),
            rested: None,
            under: HoverTarget::Unknown,
            exit: None,
            pointer: None,
        }
    }

    fn highlight(&self, view: View<'_>) -> Option<usize> {
        self.list
            .held()
            .copied()
            .filter(|&at| view.enabled(at))
            .or_else(|| match self.start {
                Opened::Pointer => None,
                Opened::First => {
                    checked(view).or_else(|| view.rows.iter().position(|row| row.enabled))
                }
                Opened::Last => view.rows.iter().rposition(|row| row.enabled),
            })
    }

    fn lit(&self, view: View<'_>) -> Option<usize> {
        self.highlight(view)
            .filter(|_| !self.list.pointed() || view.open.is_some())
    }

    fn hover_lights(&self, view: View<'_>) -> bool {
        view.open.is_none() && (self.list.pointed() || self.highlight(view).is_none())
    }

    fn active(&self, view: View<'_>) -> Option<usize> {
        match self.lit(view) {
            Some(at) => Some(at),
            None if self.list.pointed() => {
                self.rested.filter(|&at| self.highlight(view) == Some(at))
            }
            None => None,
        }
    }

    fn settle(&mut self, view: View<'_>) {
        if self.start == Opened::Pointer {
            return;
        }
        if let Some(at) = self.highlight(view) {
            self.list.set_lit(at);
        }
        self.start = Opened::Pointer;
    }

    fn light(&mut self, at: Option<usize>, view: View<'_>) {
        if !self.list.pointed() || self.rested != at {
            self.rested = None;
        }
        match at.filter(|&at| view.enabled(at)) {
            Some(at) => {
                self.list.on(listbox::Input::Point(at), &view.collection());
            }
            None => self.list.hold(None),
        }
    }

    fn on(&mut self, event: Event, view: View<'_>) -> Vec<Step> {
        match event {
            Event::List(listbox::Input::Point(at)) => self.point(at, view),
            Event::List(listbox::Input::Leave) => {
                self.under = HoverTarget::Outside;
                self.rested = None;
                match view.open {
                    Some(_) if self.exit.is_none() => self.exit = self.pointer,
                    Some(_) => {}
                    None => {
                        self.list.on(listbox::Input::Leave, &view.collection());
                    }
                }
                Vec::new()
            }
            Event::List(listbox::Input::Press(at)) => {
                if !view.enabled(at) {
                    return Vec::new();
                }
                self.exit = None;
                self.stepped(listbox::Input::Press(at), view)
            }
            Event::List(input) => self.stepped(input, view),
            Event::Rest(at) => self.rest(at, view),
            Event::Pointer(at) => {
                self.pointer = Some(at);
                self.follow_exit(view)
            }
            Event::Open => match self.highlight(view) {
                Some(at) if view.enabled(at) && view.rows[at].opens() => vec![Step::Open(at)],
                Some(_) | None => Vec::new(),
            },
            Event::Back => view.open.map(|_| Step::Close).into_iter().collect(),
        }
    }

    fn stepped(&mut self, input: listbox::Input<usize>, view: View<'_>) -> Vec<Step> {
        let rows = view.collection();
        let before = self.list.lit(&rows).copied();
        let effects = self.list.on(input, &rows);
        let after = self.list.lit(&rows).copied();
        let mut steps = Vec::new();
        if after != before && after.is_some() {
            self.exit = None;
            if view.open.is_some_and(|open| Some(open) != after) {
                steps.push(Step::Close);
            }
        }
        for effect in effects {
            steps.push(match effect {
                Effect::Reveal(reveal) => Step::Show(reveal),
                Effect::Activate(at) => activate(view, at),
            });
        }
        steps
    }

    fn point(&mut self, at: usize, view: View<'_>) -> Vec<Step> {
        self.under = HoverTarget::Row(at);
        match view.open {
            Some(open) if open == at => {
                self.exit = None;
                self.light(Some(at), view);
                Vec::new()
            }
            Some(_) if self.pointer.is_some() => {
                if self.exit.is_none() {
                    self.exit = self.pointer;
                }
                Vec::new()
            }
            Some(_) => {
                self.light(Some(at), view);
                vec![Step::Close]
            }
            None => {
                self.light(Some(at), view);
                Vec::new()
            }
        }
    }

    fn rest(&mut self, at: usize, view: View<'_>) -> Vec<Step> {
        if self.under == HoverTarget::Outside
            || matches!(self.under, HoverTarget::Row(row) if row != at)
            || view.open == Some(at)
            || !view.enabled(at)
        {
            return Vec::new();
        }
        self.exit = None;
        self.light(Some(at), view);
        self.rested = Some(at);
        if view.rows[at].opens() {
            vec![Step::Open(at)]
        } else if view.open.is_some() {
            vec![Step::Close]
        } else {
            Vec::new()
        }
    }

    fn crossing(&self, view: View<'_>) -> bool {
        let (Some(from), Some(at)) = (self.exit, self.pointer) else {
            return false;
        };
        safe::holds(from, at, view.submenu)
    }

    fn follow_exit(&mut self, view: View<'_>) -> Vec<Step> {
        let (Some(open), Some(_)) = (view.open, self.exit) else {
            return Vec::new();
        };
        if self
            .pointer
            .is_some_and(|at| safe::within(view.submenu, at))
        {
            self.exit = None;
            return Vec::new();
        }
        if self.crossing(view) {
            return Vec::new();
        }
        self.exit = None;
        let under = match self.under {
            HoverTarget::Row(at) => Some(at),
            HoverTarget::Outside | HoverTarget::Unknown => None,
        };
        self.light(under, view);
        if under == Some(open) {
            Vec::new()
        } else {
            vec![Step::Close]
        }
    }
}

fn checked(view: View<'_>) -> Option<usize> {
    let at = view
        .rows
        .iter()
        .position(|row| row.checked && row.kind == Kind::Radio)?;
    view.enabled(at).then_some(at)
}

fn activate(view: View<'_>, at: usize) -> Step {
    if view.rows[at].opens() {
        Step::Open(at)
    } else {
        Step::Choose(at)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    popup: Popup<Origin>,
    levels: Vec<Level>,
    path: Vec<usize>,
    active: usize,
}

impl Default for Menu {
    fn default() -> Menu {
        Menu {
            popup: Popup::closed(),
            levels: vec![Level::default()],
            path: Vec::new(),
            active: 0,
        }
    }
}

impl Menu {
    pub fn open(origin: Origin, how: Opened, reason: Reason) -> Menu {
        let mut menu = Menu {
            levels: vec![Level::opened(how)],
            ..Menu::default()
        };
        menu.popup.open(origin, reason);
        menu
    }

    pub fn at_point(at: Point) -> Menu {
        Menu::open(Origin::Point(at), Opened::Pointer, Reason::TriggerPress)
    }

    pub fn below(trigger: impl Into<String>, how: Opened) -> Menu {
        Menu::open(Origin::Trigger(trigger.into()), how, Reason::TriggerPress)
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub fn origin(&self) -> Option<&Origin> {
        self.popup.active().filter(|_| self.popup.is_open())
    }

    pub fn reason(&self) -> Reason {
        self.popup.reason()
    }

    pub fn close(&mut self, reason: Reason) {
        let mut popup = self.popup.clone();
        popup.close(reason);
        *self = Menu {
            popup,
            ..Menu::default()
        };
    }

    pub fn reveal(&mut self, path: &[usize]) {
        for &at in path {
            let depth = self.path.len();
            self.levels[depth].list.set_lit(at);
            self.path.push(at);
            self.levels.push(Level::default());
        }
    }

    pub fn path(&self) -> &[usize] {
        &self.path
    }

    /// Resolve an action from the current menu to its application callback path.
    /// Submenus open internally. Content rows ask the host to open a custom panel.
    /// Resolve before closing the menu or replacing the row tree. Call [accept]
    /// only when the host approves a checkbox or radio change.
    pub fn choice_path(&self, action: Act, root: &[Row]) -> Option<Vec<usize>> {
        if !self.is_open() {
            return None;
        }
        let (depth, at) = match action {
            Act::Choose { depth, at, .. } | Act::Open { depth, at, .. } => (depth, at),
            Act::Show { .. } | Act::Close { .. } => return None,
        };
        let row = self.rows(depth, root)?.get(at)?;
        if !row.enabled
            || !matches!(
                (&row.kind, action),
                (
                    Kind::Item | Kind::Checkbox | Kind::Radio,
                    Act::Choose { .. }
                ) | (Kind::Content { .. }, Act::Open { .. })
            )
        {
            return None;
        }
        let mut path = self.path.get(..depth)?.to_vec();
        path.push(at);
        Some(path)
    }

    pub fn keyed(&self) -> usize {
        self.active.min(self.path.len())
    }

    pub fn rows<'a>(&self, depth: usize, root: &'a [Row]) -> Option<&'a [Row]> {
        let mut rows = root;
        for &at in self.path.get(..depth)? {
            let Kind::Submenu(inner) = &rows.get(at).filter(|row| row.enabled)?.kind else {
                return None;
            };
            rows = inner;
        }
        Some(rows)
    }

    pub fn opened(&self, depth: usize, rows: &[Row]) -> Option<usize> {
        let content = rows
            .iter()
            .position(|row| row.enabled && row.kind == Kind::Content { open: true });
        content.or_else(|| {
            self.path.get(depth).copied().filter(|&at| {
                rows.get(at)
                    .is_some_and(|row| row.enabled && matches!(row.kind, Kind::Submenu(_)))
            })
        })
    }

    pub fn shows_content(&self, depth: usize, root: &[Row]) -> bool {
        self.rows(depth, root).is_some_and(|rows| {
            rows.iter()
                .any(|row| row.enabled && row.kind == Kind::Content { open: true })
        })
    }

    pub fn highlight(&self, depth: usize, rows: &[Row]) -> Option<usize> {
        let level = self.levels.get(depth)?;
        level.highlight(self.view(depth, rows, UNDRAWN))
    }

    pub fn lit(&self, depth: usize, rows: &[Row]) -> Option<usize> {
        let level = self.levels.get(depth)?;
        level.lit(self.view(depth, rows, UNDRAWN))
    }

    pub fn active(&self, depth: usize, rows: &[Row]) -> Option<usize> {
        let level = self.levels.get(depth)?;
        level.active(self.view(depth, rows, UNDRAWN))
    }

    pub fn hover_lights(&self, depth: usize, rows: &[Row]) -> bool {
        self.levels
            .get(depth)
            .is_some_and(|level| level.hover_lights(self.view(depth, rows, UNDRAWN)))
    }

    pub fn on(&mut self, input: Input, root: &[Row], bounds: &[Rect]) -> Vec<Act> {
        if !self.is_open() {
            return Vec::new();
        }
        self.sync(root);
        match input {
            Input::List(depth, input) => {
                let keyboard = !matches!(
                    input,
                    listbox::Input::Point(_) | listbox::Input::Leave | listbox::Input::Press(_)
                );
                if let listbox::Input::Point(at) = input
                    && self
                        .rows(depth, root)
                        .is_some_and(|rows| rows.get(at).is_some_and(|row| row.enabled))
                {
                    self.active = depth;
                }
                self.level(depth, Event::List(input), root, bounds, keyboard)
            }
            Input::Rest(depth, at) => self.level(depth, Event::Rest(at), root, bounds, false),
            Input::Pointer(at) => self.pointer(at, root, bounds),
            Input::Open => self.level(self.keyed(), Event::Open, root, bounds, true),
            Input::Back => match self.keyed() {
                0 => self.level(0, Event::Back, root, bounds, true),
                depth => self.back(depth),
            },
            Input::Shut(depth) if self.shows_content(depth, root) => {
                self.shut(depth);
                vec![Act::Close { depth }]
            }
            Input::Shut(depth) if depth > 0 && depth <= self.path.len() => self.back(depth),
            Input::Shut(_) => Vec::new(),
            Input::Highlight(at) => self.highlighted(at, root),
        }
    }

    fn highlighted(&mut self, at: Option<usize>, root: &[Row]) -> Vec<Act> {
        self.active = 0;
        let open = self.opened(0, root);
        let top = &mut self.levels[0];
        top.start = Opened::Pointer;
        top.under = HoverTarget::Outside;
        top.rested = None;
        top.exit = None;
        let at = at.filter(|&at| root.get(at).is_some_and(|row| row.enabled));
        let moved = top.list.held().copied() != at;
        top.list.hold(at);
        let shown = at
            .filter(|_| moved)
            .and_then(|at| listbox::reveal(&collection(root), at))
            .map(|reveal| Act::Show { depth: 0, reveal });
        if open.is_some_and(|open| Some(open) != at) {
            self.shut(0);
            return [Some(Act::Close { depth: 0 }), shown]
                .into_iter()
                .flatten()
                .collect();
        }
        shown.into_iter().collect()
    }

    fn view<'a>(&self, depth: usize, rows: &'a [Row], submenu: Rect) -> View<'a> {
        View {
            rows,
            open: self.opened(depth, rows),
            submenu,
        }
    }

    fn sync(&mut self, root: &[Row]) {
        let mut depth = 0;
        while let Some(rows) = self.rows(depth, root) {
            let content = rows
                .iter()
                .any(|row| row.enabled && row.kind == Kind::Content { open: true });
            let nested = self.opened(depth, rows).is_some();
            if content || !nested {
                break;
            }
            depth += 1;
        }
        self.shut(depth);
    }

    fn shut(&mut self, depth: usize) {
        self.path.truncate(depth);
        self.levels.truncate(depth + 1);
        self.active = self.active.min(depth);
    }

    fn pointer(&mut self, at: Point, root: &[Row], bounds: &[Rect]) -> Vec<Act> {
        for depth in 0..self.levels.len() {
            let Some(rows) = self.rows(depth, root) else {
                break;
            };
            let view = self.view(depth, rows, bound(bounds, depth));
            if self.levels[depth].on(Event::Pointer(at), view) == [Step::Close] {
                self.shut(depth);
                return vec![Act::Close { depth }];
            }
        }
        Vec::new()
    }

    fn level(
        &mut self,
        depth: usize,
        event: Event,
        root: &[Row],
        bounds: &[Rect],
        keyboard: bool,
    ) -> Vec<Act> {
        let Some(rows) = self.rows(depth, root) else {
            return Vec::new();
        };
        let view = self.view(depth, rows, bound(bounds, depth));
        let Some(level) = self.levels.get_mut(depth) else {
            return Vec::new();
        };
        level.settle(view);
        if keyboard && !matches!(event, Event::List(listbox::Input::Show)) {
            level.under = HoverTarget::Outside;
            level.rested = None;
        }
        let steps = level.on(event, view);
        steps
            .into_iter()
            .filter_map(|step| self.perform(depth, step, rows, keyboard))
            .collect()
    }

    fn back(&mut self, depth: usize) -> Vec<Act> {
        let parent = depth - 1;
        let trigger = self.path.get(parent).copied();
        self.shut(parent);
        self.active = parent;
        if let Some(trigger) = trigger {
            self.levels[parent].list.set_lit(trigger);
        }
        vec![Act::Close { depth: parent }]
    }

    fn perform(&mut self, depth: usize, step: Step, rows: &[Row], keyboard: bool) -> Option<Act> {
        match step {
            Step::Show(reveal) => Some(Act::Show { depth, reveal }),
            Step::Close => {
                self.shut(depth);
                Some(Act::Close { depth })
            }
            Step::Choose(at) => Some(Act::Choose {
                depth,
                at,
                close: rows.get(at).is_some_and(Row::closes_on_press),
            }),
            Step::Open(at) => {
                let row = rows.get(at)?;
                match &row.kind {
                    Kind::Submenu(inner) => self.nest(depth, at, inner, keyboard),
                    Kind::Content { .. } => {
                        if self.path.get(depth).is_some() {
                            self.shut(depth);
                        }
                    }
                    Kind::Item | Kind::Checkbox | Kind::Radio | Kind::Label | Kind::Separator => {
                        return None;
                    }
                }
                Some(Act::Open {
                    depth,
                    at,
                    keyboard,
                })
            }
        }
    }

    fn nest(&mut self, depth: usize, at: usize, inner: &[Row], keyboard: bool) {
        if self.path.get(depth) != Some(&at) {
            self.shut(depth);
            self.path.push(at);
            self.levels.push(Level::default());
        }
        if !keyboard {
            return;
        }
        self.active = depth + 1;
        let child = &mut self.levels[depth + 1];
        if child.list.held().is_none()
            && let Some(first) = collection(inner).first()
        {
            child.list.set_lit(first);
        }
    }
}

fn bound(bounds: &[Rect], depth: usize) -> Rect {
    bounds.get(depth).copied().unwrap_or(UNDRAWN)
}
