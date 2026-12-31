use leno::behavior::collection::{Collection, Item};
use leno::behavior::roving::{self, Arrow, Nav, Orientation, Rove};
use rune::{Direction, El, Key, KeyEvent, KeyHandler, Tx};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub key: String,
    pub disabled: bool,
}

impl Trigger {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            disabled: false,
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

#[derive(Clone, Debug)]
pub(super) struct Strip(Rc<Collection<'static, Trigger>>);

impl Strip {
    pub fn new(items: impl IntoIterator<Item = Trigger>) -> Self {
        Self(Rc::new(items.into_iter().map(Item::new).collect()))
    }

    pub fn get(&self, at: usize) -> Option<&Trigger> {
        self.0.key(at)
    }

    pub fn preferred(&self, selected: Option<&str>) -> Option<usize> {
        let items = self.0.items();
        items
            .iter()
            .position(|item| !item.key.disabled && selected == Some(&item.key.key))
            .or_else(|| items.iter().position(|item| !item.key.disabled))
    }

    pub fn bind<S: 'static>(
        &self,
        element: El,
        at: usize,
        orientation: Orientation,
        looping: bool,
        moved: impl Fn(&mut S, &Trigger, &mut Tx) + 'static,
    ) -> El {
        let items = self.0.clone();
        element.chain_on_key(move |s, event, tx| {
            let Some(nav) = navigation(event, tx, orientation) else {
                return false;
            };
            let rove = Rove {
                looping,
                ..Rove::default()
            };
            if let Some(next) = roving::step(&items, Some(at), nav, rove)
                && next != at
                && let Some(item) = items.key(next)
            {
                tx.focus(item.key.clone(), true);
                if !item.disabled {
                    moved(s, item, tx);
                }
            }
            true
        })
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "leave unrelated Rune keys to the host"
)]
fn navigation(event: &KeyEvent, tx: &Tx, orientation: Orientation) -> Option<Nav> {
    let mods = event.mods;
    if !tx.key_on_focused() || mods.cmd || mods.ctrl || mods.alt || mods.logo || mods.shift {
        return None;
    }
    let arrow = match event.key {
        Key::Home => return Some(Nav::First),
        Key::End => return Some(Nav::Last),
        Key::Left => Arrow::Left,
        Key::Right => Arrow::Right,
        Key::Up => Arrow::Up,
        Key::Down => Arrow::Down,
        _ => return None,
    };
    Nav::arrow(
        arrow.inline(tx.key_direction() == Direction::Rtl),
        orientation,
    )
}

pub(super) fn scope(element: El, orientation: Orientation) -> El {
    let axis = match orientation {
        Orientation::Horizontal => rune::Orientation::Horizontal,
        Orientation::Vertical => rune::Orientation::Vertical,
    };
    element
        .focus_group()
        .no_focus_follows()
        .orientation(axis)
        .chain_on_key_handler(KeyHandler::any(move |event, _| {
            let mods = event.mods;
            !(mods.cmd || mods.alt || mods.ctrl || mods.logo || mods.shift)
                && matches!(
                    (orientation, &event.key),
                    (Orientation::Horizontal, Key::Up | Key::Down)
                        | (Orientation::Vertical, Key::Left | Key::Right)
                )
        }))
}
