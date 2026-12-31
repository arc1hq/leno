use leno::behavior::choice::{Choice, Input};
use leno::behavior::roving::{Arrow, Item, Key, KeyEvent, Orientation, RovingFocus};
use leno::{Popup, Reason};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Guide {
    popup: Popup<u8>,
    focus: RovingFocus<u8, u8>,
    picks: Choice<u8>,
}

#[wasm_bindgen]
impl Guide {
    pub fn start() -> Self {
        let mut focus = RovingFocus::default();
        focus.options.axis = Orientation::Horizontal.into();
        focus.options.looping = true;
        for id in 0..3 {
            focus.bind(Item::new(id, id));
        }
        focus.after_bind(None);
        Self {
            popup: Popup::closed(),
            focus,
            picks: Choice::multiple(Vec::new()),
        }
    }

    pub fn popup(&mut self, trigger: u8) -> String {
        let change = match trigger {
            0 | 1 => self.popup.ask_press(trigger, false),
            2 => self.popup.ask_close(Reason::EscapeKey),
            3 => self.popup.ask_close(Reason::OutsidePress),
            _ => self.popup.ask_close(Reason::ClosePress),
        };
        if let Some(change) = change {
            self.popup.apply(change);
        }
        format!("{:?}", self.popup.reason())
    }

    pub fn expanded(&self, trigger: u8) -> bool {
        self.popup.open_from(&trigger)
    }

    pub fn focus(&mut self, index: u8, key: &str) -> Option<u8> {
        let key = match key {
            "ArrowLeft" => Key::Arrow(Arrow::Left),
            "ArrowRight" => Key::Arrow(Arrow::Right),
            "Home" => Key::Home,
            "End" => Key::End,
            _ => {
                self.focus.focused(&index);
                return None;
            }
        };
        self.focus
            .keydown(KeyEvent::new(key), &index)
            .map(|m| m.key)
    }

    pub fn pick(&mut self, item: u8, extend: bool) -> Vec<u8> {
        if extend {
            self.picks.on(Input::Range(item, &[0, 1, 2, 3, 4]));
        } else {
            self.picks.on(Input::Press(item));
        }
        self.picks.value().to_vec()
    }
}
