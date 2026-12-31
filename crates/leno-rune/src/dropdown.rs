use crate::menu::{self, Act, Event, Input, Menu, Opened};
use leno::behavior::listbox::{Input as List, Reveal};
use leno::behavior::roving::Nav;
use leno::pattern::menu::{OPEN_DELAY, REST_DELAY, UNDRAWN};
use leno::{Ms, Point, Reason, Rect};
use rune::{Align, Direction, El, KeyEvent, PointerEvent, Side, Tx, col, el};

pub use crate::menu::{Kind, Row};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug)]
pub struct Dropdown {
    key: String,
    rows: Vec<Row>,
    menu: Menu,
    bounds: Vec<Rect>,
    point: Option<Point>,
    /// What had focus inside a context area, to return to.
    back: Option<String>,
    side: Side,
    align: Align,
    gap: f32,
    rtl: bool,
    controlled: bool,
    /// Hang from an `:origin` inside the trigger instead of the trigger.
    inset: bool,
}

impl Dropdown {
    pub fn new(key: impl Into<String>, rows: Vec<Row>) -> Self {
        Self {
            key: key.into(),
            rows,
            menu: Menu::default(),
            bounds: Vec::new(),
            point: None,
            back: None,
            side: Side::Bottom,
            align: Align::Start,
            gap: 0.0,
            rtl: false,
            controlled: false,
            inset: false,
        }
    }

    #[must_use]
    pub fn placement(mut self, side: Side, align: Align, gap: f32) -> Self {
        self.side = side;
        self.align = align;
        self.gap = gap;
        self
    }

    #[must_use]
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// The menu of one trigger in a bar, which draws its own origin.
    pub(crate) fn in_bar(mut self) -> Self {
        self.inset = true;
        self.controlled = true;
        self
    }

    /// The row that the arrow keys act on.
    pub(crate) fn lit(&self) -> Option<&Row> {
        let depth = self.menu.keyed();
        let rows = self.menu.rows(depth, &self.rows)?;
        rows.get(self.menu.highlight(depth, rows)?)
    }

    pub fn is_rtl(&self) -> bool {
        self.rtl
    }

    /// Leave checkbox and radio values unchanged until the host calls
    /// [`Self::accept`] or supplies updated checked values. Opening, dismissal,
    /// and each row's close policy still run in both modes.
    #[must_use]
    pub fn controlled(mut self, controlled: bool) -> Self {
        self.controlled = controlled;
        self
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Edit values in place. Use [`Self::replace_rows`] for structural changes
    /// so an open submenu cannot activate a different row at an old index.
    pub fn rows_mut(&mut self) -> &mut Vec<Row> {
        &mut self.rows
    }

    /// Replace the row tree and cancel outstanding menu navigation.
    pub fn replace_rows(&mut self, rows: Vec<Row>, tx: &mut Tx) {
        self.close(Reason::Imperative, tx);
        self.rows = rows;
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn menu(&self) -> &Menu {
        &self.menu
    }

    pub fn is_open(&self) -> bool {
        self.menu.is_open()
    }

    pub fn panel_key(&self, depth: usize) -> String {
        format!("{}:panel:{depth}", self.key)
    }

    pub fn item_key(&self, depth: usize, at: usize) -> String {
        format!("{}:item:{depth}:{at}", self.key)
    }

    pub fn open(&mut self, how: Opened, tx: &mut Tx) {
        self.menu = Menu::below(&self.key, how);
        self.point = None;
        self.bounds.clear();
        if let Some(at) = self.menu.highlight(0, &self.rows) {
            tx.scroll_into_view(self.item_key(0, at));
        }
        tx.focus_when_shown(self.panel_key(0), false);
    }

    /// Open the menu of a context area, at a point in the window and in the area.
    fn open_at(&mut self, p: PointerEvent, tx: &mut Tx) {
        self.menu = Menu::at_point([p.window_x, p.window_y]);
        self.point = Some([p.x, p.y]);
        self.bounds.clear();
        if tx.focus_within(&self.key) {
            self.back = tx.focused().map(str::to_owned);
        }
        if tx.by_keys() {
            self.apply(Input::List(0, List::Nav(Nav::First)), tx);
        }
        tx.focus_when_shown(self.panel_key(0), false);
    }

    pub fn close(&mut self, reason: Reason, tx: &mut Tx) {
        if self.is_open() {
            self.menu.close(reason);
            self.bounds.clear();
            self.point = None;
            let back = self.back.take();
            tx.return_focus(
                back.as_ref().unwrap_or(&self.key),
                reason == Reason::EscapeKey || tx.focus_visible(),
            );
        }
    }

    /// Apply a checkbox toggle or radio selection to an enabled path. Returns
    /// false for invalid paths and rows without checked state. Call once in
    /// the choice callback, before replacing or reordering the rows.
    pub fn accept(&mut self, path: &[usize]) -> bool {
        leno::pattern::menu::accept(&mut self.rows, path)
    }

    pub fn on(&mut self, event: Event, tx: &mut Tx) -> Option<Vec<usize>> {
        let input = match event {
            Event::Open(how) => {
                self.open(how, tx);
                return None;
            }
            Event::Dismiss(Reason::EscapeKey) if !self.menu.path().is_empty() => {
                Input::Shut(self.menu.path().len())
            }
            Event::Dismiss(reason) => {
                self.close(reason, tx);
                return None;
            }
            Event::Input(input) if self.is_open() => input,
            Event::Input(_) => return None,
        };
        self.apply(input, tx)
    }

    fn apply(&mut self, input: Input, tx: &mut Tx) -> Option<Vec<usize>> {
        let mut selected = None;
        for action in self.menu.on(input, &self.rows, &self.bounds) {
            if let Some(path) = self.menu.choice_path(action, &self.rows) {
                if !self.controlled {
                    self.accept(&path);
                }
                selected = Some(path);
            }
            match action {
                Act::Choose { close: true, .. } => self.close(Reason::ItemPress, tx),
                Act::Show { depth, reveal } => match reveal {
                    Reveal::Head(at) | Reveal::Row(at) => {
                        tx.scroll_into_view(self.item_key(depth, at));
                    }
                    Reveal::Start => tx.scroll_to_y(self.panel_key(depth), 0.0),
                },
                Act::Open { .. } | Act::Choose { close: false, .. } => {}
                Act::Close { depth } => self.bounds.truncate(depth),
            }
        }
        selected
    }

    pub fn view<S: 'static>(
        &self,
        trigger: El,
        panel: impl Fn(usize) -> El,
        item: impl Fn(&Row, bool) -> El,
        get: impl Fn(&mut S) -> &mut Self + Clone + 'static,
        choose: impl Fn(&mut S, &[usize], &mut Tx) + Clone + 'static,
    ) -> El {
        let send = handler(get.clone(), choose);
        let mut trigger = menu::trigger(trigger.key(&self.key), self.is_open(), send.clone());
        if self.is_open() {
            trigger = trigger.controls(self.panel_key(0));
        }
        let mut root = col().child(trigger);
        if self.is_open() {
            root = crate::overlay::mount(root, self.surface(panel, item, get, send));
        }
        root
    }

    /// Open the menu over `target` where it is right-clicked or held by touch.
    /// The menu key and Shift+F10 open it below what has focus in the target.
    pub fn context<S: 'static>(
        &self,
        target: El,
        panel: impl Fn(usize) -> El,
        item: impl Fn(&Row, bool) -> El,
        get: impl Fn(&mut S) -> &mut Self + Clone + 'static,
        choose: impl Fn(&mut S, &[usize], &mut Tx) + Clone + 'static,
    ) -> El {
        let open = get.clone();
        let target = target
            .key(&self.key)
            .focusable(true)
            .has_popup(rune::HasPopup::Menu)
            .expanded(self.is_open())
            .on_secondary_press_local(move |s: &mut S, p, tx| open(s).open_at(p, tx));
        let mut root = col().key(format!("{}:area", self.key)).child(target);
        if let Some([x, y]) = self.point {
            // The column can be wider than the target, which may scroll what it holds.
            let corner = |key: &str| rune::memo::layout(key).unwrap_or_default();
            let [left, top, ..] = corner(&format!("{}:area", self.key));
            let [x0, y0, ..] = corner(&self.key);
            let (x, y) = (x + x0 - left, y + y0 - top);
            root = root.child(
                el().key(format!("{}:origin", self.key))
                    .absolute(x, y)
                    .size(0.1, 0.1)
                    .unmirrored(),
            );
        }
        if self.is_open() {
            let send = handler(get.clone(), choose);
            root = crate::overlay::mount(
                root,
                self.surface(panel, item, get, send)
                    .modal_secondary_repost(true),
            );
        }
        root
    }
}

fn handler<S: 'static>(
    get: impl Fn(&mut S) -> &mut Dropdown + Clone + 'static,
    choose: impl Fn(&mut S, &[usize], &mut Tx) + Clone + 'static,
) -> impl Fn(&mut S, Event, &mut Tx) + Clone + 'static {
    move |s, event, tx| {
        if let Some(path) = get(s).on(event, tx) {
            choose(s, &path, tx);
        }
    }
}

impl Dropdown {
    fn key_event(&self, event: &KeyEvent, tx: &Tx) -> Option<Event> {
        let rtl = self.rtl || tx.key_direction() == Direction::Rtl;
        menu::key(event, self.menu.keyed(), Ms::secs(tx.clock()), rtl)
    }

    pub(crate) fn surface<S: 'static>(
        &self,
        panel: impl Fn(usize) -> El,
        item: impl Fn(&Row, bool) -> El,
        get: impl Fn(&mut S) -> &mut Self + Clone + 'static,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let mut child = None;
        for depth in (0..=self.menu.path().len()).rev() {
            let Some(rows) = self.menu.rows(depth, &self.rows) else {
                continue;
            };
            let anchor = if depth == 0 {
                if self.point.is_some() || self.inset {
                    format!("{}:origin", self.key)
                } else {
                    self.key.clone()
                }
            } else {
                self.item_key(depth - 1, self.menu.path()[depth - 1])
            };
            let (side, align, gap) = if depth == 0 {
                (self.side, self.align, self.gap)
            } else {
                // Right-to-left layout swaps the sides.
                (Side::Right, Align::Start, 0.0)
            };
            let mut panel = panel(depth)
                .key(self.panel_key(depth))
                .role("menu")
                .anchored_fit(anchor, side, align, gap);
            if self.rtl {
                panel = panel.dir(Direction::Rtl);
            }
            if depth > 0 {
                let bounds = get.clone();
                panel = panel.on_screen_layout(move |s: &mut S, rect| {
                    let menu = bounds(s);
                    if menu.bounds.len() < depth {
                        menu.bounds.resize(depth, UNDRAWN);
                    }
                    menu.bounds[depth - 1] = rect;
                });
            }
            let highlighted = self.menu.highlight(depth, rows);
            if let Some(at) = highlighted {
                panel = panel.active_descendant(self.item_key(depth, at));
            }
            for (at, row) in rows.iter().enumerate() {
                let element = item(row, highlighted == Some(at)).preserve_focus_on_press(true);
                panel = panel.child(self.render_item(element, depth, at, row, send.clone()));
            }
            if let Some(inner) = child {
                // A panel that scrolls clips what it holds.
                panel = crate::overlay::mount(panel, inner);
            }
            child = Some(panel);
        }
        let mut root = child.unwrap_or_else(col);
        let active = self.menu.keyed();
        if active > 0
            && let Some(rows) = self.menu.rows(active, &self.rows)
            && let Some(at) = self.menu.highlight(active, rows)
        {
            root = root.active_descendant(self.item_key(active, at));
        }
        let dismiss = send.clone();
        root.focusable(true)
            .tab_index(-1)
            .modal_tx(true, move |s: &mut S, tx| {
                dismiss(s, Event::Dismiss(Reason::OutsidePress), tx);
            })
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                let Some(action) = get(s).key_event(event, tx) else {
                    return false;
                };
                menu::dispatch_key(s, action, tx, &send);
                true
            })
    }

    fn render_item<S: 'static>(
        &self,
        element: El,
        depth: usize,
        at: usize,
        row: &Row,
        send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
    ) -> El {
        let mut item = menu::action(
            element.key(self.item_key(depth, at)),
            depth,
            at,
            row,
            send.clone(),
        );
        if row.opens() {
            let expanded = self.menu.path().get(depth) == Some(&at)
                || matches!(row.kind, Kind::Content { open: true });
            item = item.expanded(expanded);
            if expanded {
                item = item.controls(self.panel_key(depth + 1));
            }
        }
        if !row.enabled {
            return item;
        }
        let point = send.clone();
        let delay = if row.opens() { OPEN_DELAY } else { REST_DELAY };
        item.on_pointer_move_local(move |s: &mut S, p, tx| {
            if !p.touch() {
                point(s, Event::Input(Input::List(depth, List::Point(at))), tx);
                point(
                    s,
                    Event::Input(Input::Pointer([p.window_x, p.window_y])),
                    tx,
                );
            }
        })
        .hover_delays(delay.into(), std::time::Duration::ZERO)
        .on_hover_change(move |s: &mut S, inside, tx| {
            let input = if inside {
                Input::Rest(depth, at)
            } else {
                Input::List(depth, List::Leave)
            };
            send(s, Event::Input(input), tx);
        })
    }
}
