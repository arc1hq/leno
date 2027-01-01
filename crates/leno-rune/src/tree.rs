//! A tree with one Tab stop. Keep focus on the tree and draw its visible rows. A [`Reorder`]
//! also lets people move its rows.

mod reorder;

use std::collections::HashMap;

use leno::Ms;
use leno::behavior::listbox::Input as List;
use leno::pattern::tree::{Event as Change, Input, Tree};
use rune::{Direction, El, Key, KeyEvent, Tx};

pub use leno::behavior::listbox::Reveal;
pub use leno::behavior::roving::Nav;
pub use leno::behavior::tree_collection::{TreeItemData, tree_from_paths};

pub use reorder::{Limits, MoveEvent, Moved, Reorder, Target};

use crate::listbox;
use crate::scroll_area::ScrollArea;

/// One item with its children. `children` is `Some` for a branch, even an empty one.
pub type Item = TreeItemData<String>;

/// What the tree reports. Pass it to [`Model::on`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Input(Input<String>),
    /// The pointer moved onto a row, or left the rows.
    Hover(Option<String>),
    Focus(bool),
}

/// The open branches, the highlight and the selected key of one tree.
#[derive(Clone, Debug)]
pub struct Model {
    tree: Tree<String>,
    selected: Option<String>,
    hovered: Option<String>,
    area: ScrollArea,
    moves: reorder::Moves,
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

impl Model {
    /// Start with every branch closed and nothing selected.
    pub fn new() -> Self {
        Self {
            tree: Tree::new(),
            selected: None,
            hovered: None,
            area: ScrollArea::new(),
            moves: reorder::Moves::default(),
        }
    }

    #[must_use]
    pub fn opened<K: Into<String>>(mut self, keys: impl IntoIterator<Item = K>) -> Self {
        self.tree = self.tree.opened(keys.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub fn selected(mut self, key: impl Into<String>) -> Self {
        self.selected = Some(key.into());
        self
    }

    /// Where the tree is scrolled, for its viewport and bars.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    /// The open branches, for saving them.
    pub fn open(&self) -> &[String] {
        self.tree.open()
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.open().iter().any(|open| open == key)
    }

    pub fn selection(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    pub fn is_selected(&self, key: &str) -> bool {
        self.selection() == Some(key)
    }

    /// Select from the app, or clear the selection. The branches stay as they are.
    pub fn select(&mut self, key: Option<String>) {
        self.selected = key;
    }

    /// The row that keys act on.
    pub fn highlight(&self) -> Option<&String> {
        self.tree.highlight()
    }

    /// Whether the pointer is on an item. None is while the pointer drags one.
    pub fn is_hovered(&self, key: &str) -> bool {
        !self.moves.is_dragging() && self.hovered.as_deref() == Some(key)
    }

    /// The visible rows, top to bottom.
    pub fn rows<'a>(&self, items: &'a [Item]) -> Vec<Row<'a>> {
        let rows = self.tree.rows(items);
        let mut sizes: HashMap<Option<&String>, usize> = HashMap::new();
        for row in &rows {
            *sizes.entry(row.parent).or_default() += 1;
        }
        let mut seen: HashMap<Option<&String>, usize> = HashMap::new();
        rows.into_iter()
            .map(|row| {
                let position = seen.entry(row.parent).or_default();
                *position += 1;
                Row {
                    item: row.item,
                    level: row.level,
                    position: *position,
                    size: sizes.get(&row.parent).copied().unwrap_or(1),
                    open: row.open,
                }
            })
            .collect()
    }

    /// Apply an event and scroll the tree with this `id` to a moved highlight.
    /// Returns true when the selection changed.
    pub fn on(&mut self, id: &str, event: Event, items: &[Item], tx: &mut Tx) -> bool {
        let input = match event {
            Event::Hover(row) => {
                self.hovered = row;
                return false;
            }
            Event::Focus(true) if tx.focus_visible() => {
                self.enter(items);
                Input::Enter
            }
            Event::Focus(_) => return false,
            Event::Input(input) => {
                let point = matches!(input, Input::Press(_) | Input::Toggle(_));
                if !point {
                    self.hovered = None;
                    if self.highlight().is_none() {
                        self.enter(items);
                    }
                }
                input
            }
        };
        let before = self.selected.clone();
        for change in self.tree.on(input, items) {
            match change {
                Change::Show(target) => reveal(id, &target, tx),
                Change::Opened(..) => {}
                Change::Activate(key) => {
                    self.tree.on(Input::Toggle(key.clone()), items);
                    self.selected = Some(key);
                }
            }
        }
        self.selected != before
    }

    /// Start from the selected row when it is in view.
    fn enter(&mut self, items: &[Item]) {
        let Some(key) = self.selected.clone() else {
            return;
        };
        let rows = self.tree.rows(items);
        let shown = rows
            .iter()
            .any(|row| row.item.value == key && !row.item.disabled);
        if self.highlight().is_none() && shown {
            self.tree.set_highlight(key);
        }
    }
}

/// A visible row and its place among its siblings.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub item: &'a Item,
    /// 1 for the outermost items.
    pub level: usize,
    pub position: usize,
    pub size: usize,
    pub open: bool,
}

impl Row<'_> {
    pub fn is_branch(&self) -> bool {
        self.item.children.is_some()
    }
}

/// The element key of a row. Item keys may hold slashes, which separate keys in a Rune path.
pub fn row_key(id: &str, key: &str) -> String {
    format!("{id}-row-{}", crate::drag::escaped(key))
}

/// The element key of the scrolling view.
pub fn view_key(id: &str) -> String {
    format!("{id}-rows")
}

/// Scroll a row into the tree's view.
pub fn reveal(id: &str, target: &Reveal<String>, tx: &mut Tx) {
    match target {
        Reveal::Start => tx.scroll_to_y(view_key(id), 0.0),
        Reveal::Head(key) | Reveal::Row(key) => {
            tx.scroll_into_view_in(view_key(id), row_key(id, key));
        }
    }
}

/// Bind the scrolling view that holds the rows, keyed [`view_key`].
pub fn surface<S: 'static>(
    element: El,
    id: &str,
    model: &Model,
    rows: &[Row<'_>],
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let (focus, leave) = (send.clone(), send.clone());
    let lit = model
        .highlight()
        .filter(|key| rows.iter().any(|row| row.item.value == **key));
    let element = match lit {
        Some(key) => element.active_descendant(row_key(id, key)),
        None => element,
    };
    crate::overlay::listed(element)
        .role("tree")
        .focusable(true)
        .on_hover_change(move |s: &mut S, inside, tx| {
            if inside {
                tx.live_only();
            } else {
                leave(s, Event::Hover(None), tx);
            }
        })
        .chain_on_focus_change(move |s, inside, tx| focus(s, Event::Focus(inside), tx))
        .chain_on_key(move |s, event, tx| {
            let rtl = tx.key_direction() == Direction::Rtl;
            let Some(input) = key(event, rtl, Ms::secs(tx.clock())) else {
                return false;
            };
            if !tx.key_repeat() || !matches!(input, Input::Activate | Input::Space { .. }) {
                send(s, Event::Input(input), tx);
            }
            true
        })
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated keys to Rune"
)]
fn key(event: &KeyEvent, rtl: bool, now: Ms) -> Option<Input<String>> {
    if listbox::plain(event) {
        match &event.key {
            Key::Right if !rtl => return Some(Input::In),
            Key::Left if rtl => return Some(Input::In),
            Key::Left | Key::Right => return Some(Input::Out),
            Key::Text(text) if text == "*" => return Some(Input::OpenSiblings),
            _ => {}
        }
    }
    match listbox::key(event, now)? {
        List::<String>::Nav(nav) => Some(Input::Nav(nav)),
        List::Activate => Some(Input::Activate),
        List::Space { now } => Some(Input::Space { now }),
        List::Type { c, now } => Some(Input::Type { c, now }),
        _ => None,
    }
}

/// Bind a row. A press selects it, and opens or closes a branch.
pub fn row<S: 'static>(
    element: El,
    id: &str,
    row: &Row<'_>,
    model: &Model,
    send: impl Fn(&mut S, Event, &mut Tx) + Clone + 'static,
) -> El {
    let key = &row.item.value;
    let mut element = element
        .key(row_key(id, key))
        .role("treeitem")
        .label(row.item.label.as_str())
        .level(row.level.try_into().unwrap_or(u8::MAX).into())
        .position_in_set(row.position, row.size)
        .focusable(false);
    element = listbox::selected(element, model.is_selected(key));
    if row.is_branch() {
        element = element.expanded(row.open);
    }
    if row.item.disabled {
        return element.disabled(true);
    }
    let hovered = model.is_hovered(key);
    let (over, press) = (key.clone(), key.clone());
    let hover = send.clone();
    element
        .on_pointer_move_local(move |s: &mut S, _, tx| {
            if hovered {
                tx.live_only();
            } else {
                hover(s, Event::Hover(Some(over.clone())), tx);
            }
        })
        .on_press(move |s: &mut S, tx: &mut Tx| {
            send(s, Event::Input(Input::Press(press.clone())), tx);
        })
}

/// Bind the chevron of a branch, which opens and closes it without selecting it.
pub fn chevron<S: 'static>(
    element: El,
    row: &Row<'_>,
    send: impl Fn(&mut S, Event, &mut Tx) + 'static,
) -> El {
    let key = row.item.value.clone();
    let element = element.focusable(false).a11y_hidden();
    if row.item.disabled {
        return element;
    }
    element.on_press(move |s: &mut S, tx: &mut Tx| {
        send(s, Event::Input(Input::Toggle(key.clone())), tx);
    })
}
