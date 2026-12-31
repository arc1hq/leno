//! A bar of menus with one Tab stop. Keep a [`Menubar`] in your state and pass
//! the triggers and rows on each render.

use std::rc::Rc;

use leno::behavior::hover::PATIENT_CLICK;
use leno::pattern::menu::Opened;
use leno::pattern::menubar::{Effect, Input, Menubar as Bar};
use leno::{Ms, Reason};
use rune::{
    Align, Direction, El, HasPopup, Key, KeyEvent, Orientation, Side, Transition, Tx, el, memo,
};

pub use crate::dropdown::{Dropdown, Kind, Row};
use crate::menu::{self, Event};

/// One trigger and the rows of its menu. The app keeps the state of every check.
pub struct Item {
    pub trigger: El,
    pub rows: Vec<Row>,
    pub enabled: bool,
}

/// Which menu is open and which trigger takes Tab.
#[derive(Clone, Debug)]
pub struct Menubar {
    id: String,
    bar: Bar,
    menu: Dropdown,
    rtl: bool,
    /// When the pointer opened the menu, by reaching its trigger.
    hovered: Option<Ms>,
}

type Menus = Rc<[(Vec<Row>, bool)]>;

/// A closed bar. `id` is the bar's key.
pub fn new(id: impl Into<String>) -> Menubar {
    Menubar::new(id)
}

impl Menubar {
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            menu: Dropdown::new(format!("{id}:0"), Vec::new()),
            id,
            bar: Bar::new(),
            rtl: false,
            hovered: None,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Lay the menus out from right to left.
    #[must_use]
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    /// The menu that is open.
    pub fn open(&self) -> Option<usize> {
        self.bar.open().filter(|_| self.menu.is_open())
    }

    /// The controller of the open menu, for the keys of its panels and rows.
    pub fn menu(&self) -> &Dropdown {
        &self.menu
    }

    pub fn trigger_key(&self, at: usize) -> String {
        format!("{}:{at}", self.id)
    }

    /// Close the open menu and return focus to its trigger.
    pub fn close(&mut self, reason: Reason, tx: &mut Tx) {
        self.menu.close(reason, tx);
        self.bar.on(Input::Closed, &[]);
    }

    fn apply(&mut self, input: Input, menus: &Menus, tx: &mut Tx) {
        let hover = matches!(input, Input::Hover(_));
        let on: Vec<bool> = menus.iter().map(|(_, on)| *on).collect();
        let was = self.open();
        let effects = self.bar.on(input, &on);
        if effects.is_empty() {
            return;
        }
        self.hovered = hover.then(|| Ms::secs(tx.clock()));
        for effect in effects {
            match effect {
                Effect::Close(_) if self.bar.open().is_some() => {}
                Effect::Close(_) => self.menu.close(Reason::TriggerPress, tx),
                Effect::Open(at, how) => {
                    let Some((rows, _)) = menus.get(at) else {
                        continue;
                    };
                    self.menu = Dropdown::new(self.trigger_key(at), rows.clone())
                        .rtl(self.rtl)
                        .in_bar();
                    self.menu.open(how, tx);
                    if was.is_some() {
                        // The next menu takes the place of the last one at once.
                        tx.instant();
                    }
                }
                Effect::Focus(at) => tx.focus(self.trigger_key(at), tx.by_keys()),
            }
        }
    }

    /// Whether a press only repeats the hover that opened this menu.
    fn repeats(&self, at: usize, tx: &Tx) -> bool {
        self.open() == Some(at)
            && self
                .hovered
                .is_some_and(|since| Ms::secs(tx.clock()).since(since) < PATIENT_CLICK)
    }

    fn press(&mut self, at: usize, menus: &Menus, tx: &mut Tx) {
        if self.repeats(at, tx) {
            tx.live_only();
        } else {
            self.apply(Input::Press(at), menus, tx);
        }
    }

    /// Give the open menu's event to the bar or the menu.
    fn on(&mut self, event: Event, menus: &Menus, tx: &mut Tx) -> Option<(usize, Vec<usize>)> {
        let at = self.open()?;
        if let Some((rows, _)) = menus.get(at) {
            self.menu.rows_mut().clone_from(rows);
        }
        match event {
            Event::Input(menu::Input::Back) if self.menu.menu().keyed() == 0 => {
                self.apply(Input::Previous, menus, tx);
                return None;
            }
            Event::Input(menu::Input::Open)
                if !self
                    .menu
                    .lit()
                    .is_some_and(|row| row.enabled && row.opens()) =>
            {
                self.apply(Input::Next, menus, tx);
                return None;
            }
            Event::Input(_) | Event::Open(_) | Event::Dismiss(_) => {}
        }
        self.hovered = None;
        let path = self.menu.on(event, tx);
        if !self.menu.is_open() {
            self.bar.on(Input::Closed, &[]);
        }
        path.map(|path| (at, path))
    }

    /// Bind the triggers inside `root` and draw the open menu, `gap` below its
    /// trigger and starting `reach` before it. `panel` receives the depth and
    /// `choose` the menu and the path through its rows.
    pub fn view<S: 'static>(
        &self,
        root: El,
        items: Vec<Item>,
        (gap, reach): (f32, f32),
        (panel, row): (impl Fn(&Dropdown, usize) -> El, impl Fn(&Row, bool) -> El),
        get: impl Fn(&mut S) -> &mut Self + Clone + 'static,
        choose: impl Fn(&mut S, usize, &[usize], &mut Tx) + Clone + 'static,
    ) -> El {
        let (triggers, menus): (Vec<El>, Vec<(Vec<Row>, bool)>) = items
            .into_iter()
            .map(|item| (item.trigger, (item.rows, item.enabled)))
            .unzip();
        let menus: Menus = menus.into();
        let on: Vec<bool> = menus.iter().map(|(_, on)| *on).collect();
        let stop = self.bar.stop(&on);
        let mut root = root
            .key(&self.id)
            .role("menubar")
            .orientation(Orientation::Horizontal);
        if self.rtl {
            root = root.dir(Direction::Rtl);
        }
        for (at, trigger) in triggers.into_iter().enumerate() {
            let on = on.get(at).copied().unwrap_or(false);
            let trigger = self.trigger(trigger, (at, on, stop == Some(at)), &menus, &get);
            root = root.child(
                trigger.child(
                    el().key(format!("{}:origin", self.trigger_key(at)))
                        .pin(Some(-reach), Some(0.0), None, Some(0.0))
                        .w(0.1),
                ),
            );
        }
        let Some(at) = self.open() else {
            return root;
        };
        let Some((rows, true)) = menus.get(at) else {
            let close = move |s: &mut S, tx: &mut Tx| get(s).close(Reason::Disabled, tx);
            let gone = el().key(format!("{}:gone", self.id)).absolute(0.0, 0.0);
            return root.child(gone.on_mount(close));
        };
        let mut open = self.menu.clone().placement(Side::Bottom, Align::Start, gap);
        open.rows_mut().clone_from(rows);
        let menu = get.clone();
        let send = {
            let (get, menus) = (get.clone(), menus.clone());
            move |s: &mut S, event, tx: &mut Tx| {
                if let Some((at, path)) = get(s).on(event, &menus, tx) {
                    choose(s, at, &path, tx);
                }
            }
        };
        let mut surface = open.surface(
            |depth| panel(&open, depth),
            row,
            move |s: &mut S| &mut menu(s).menu,
            send,
        );
        for at in 0..menus.len() {
            surface = self.reach(surface, at, &menus, &get);
        }
        crate::overlay::mount(root, surface)
    }

    fn trigger<S: 'static>(
        &self,
        trigger: El,
        (at, on, stop): (usize, bool, bool),
        menus: &Menus,
        get: &(impl Fn(&mut S) -> &mut Self + Clone + 'static),
    ) -> El {
        let open = self.open() == Some(at);
        let trigger = trigger
            .key(self.trigger_key(at))
            .role("menuitem")
            .has_popup(HasPopup::Menu)
            .expanded(open);
        if !on {
            return trigger.disabled(true);
        }
        let trigger = if open {
            trigger.controls(self.menu.panel_key(0))
        } else {
            trigger
        };
        let (pressed, focused, keyed) = (get.clone(), get.clone(), get.clone());
        let (press_menus, focus_menus, key_menus) = (menus.clone(), menus.clone(), menus.clone());
        trigger
            .focusable(true)
            .tab_index(if stop { 0 } else { -1 })
            .on_press(move |s: &mut S, tx: &mut Tx| {
                pressed(s).press(at, &press_menus, tx);
            })
            .on_focus_change(move |s: &mut S, inside, tx| {
                if inside {
                    focused(s).apply(Input::Focus(at), &focus_menus, tx);
                } else {
                    tx.live_only();
                }
            })
            .chain_on_key(move |s: &mut S, event: &KeyEvent, tx| {
                let bar = keyed(s);
                let rtl = bar.rtl || tx.key_direction() == Direction::Rtl;
                let Some(input) = key(event, rtl) else {
                    return false;
                };
                if !(tx.key_repeat() && matches!(input, Input::Open(_))) {
                    bar.apply(input, &key_menus, tx);
                }
                true
            })
    }

    /// The open menu takes the pointer from everything around it. Take it back
    /// over the triggers.
    fn reach<S: 'static>(
        &self,
        surface: El,
        at: usize,
        menus: &Menus,
        get: &(impl Fn(&mut S) -> &mut Self + Clone + 'static),
    ) -> El {
        let key = self.trigger_key(at);
        let on = menus.get(at).is_some_and(|(_, on)| *on);
        let Some([x, y, w, h]) = memo::window_layout(&key).filter(|_| on) else {
            return surface;
        };
        let (hovered, pressed) = (get.clone(), get.clone());
        let (hover_menus, press_menus) = (menus.clone(), menus.clone());
        let over = el()
            .key(format!("{key}:over"))
            .absolute(x, y)
            .unmirrored()
            .size(w, h)
            .a11y_hidden()
            .transition(Transition::none())
            .on_pointer_move_local(move |s: &mut S, p, tx| {
                let bar = hovered(s);
                if p.touch() || bar.open() == Some(at) {
                    tx.live_only();
                } else {
                    bar.apply(Input::Hover(at), &hover_menus, tx);
                }
            })
            .on_press(move |s: &mut S, tx: &mut Tx| {
                pressed(s).press(at, &press_menus, tx);
            });
        crate::overlay::mount(surface, over)
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "pass unrelated Rune keys through"
)]
fn key(event: &KeyEvent, rtl: bool) -> Option<Input> {
    if !crate::listbox::plain(event) {
        return None;
    }
    Some(match &event.key {
        Key::Right | Key::Left if (event.key == Key::Right) == rtl => Input::Previous,
        Key::Right | Key::Left => Input::Next,
        Key::Home => Input::First,
        Key::End => Input::Last,
        Key::Down | Key::Enter => Input::Open(Opened::First),
        Key::Up => Input::Open(Opened::Last),
        Key::Text(text) if text == " " => Input::Open(Opened::First),
        _ => return None,
    })
}
