use super::{Dropdown, Row, Selection, Trigger};
use crate::flyout::{Place, SendEvent};
use gpui::{App, Div, Point, Window};
use std::rc::Rc;

impl Dropdown {
    /// Open the menu over an area: at the pointer on a right click or a long
    /// press, and at the area's corner on the menu key or Shift+F10. Focus moves
    /// to the area while the menu is open, then back.
    pub fn bind_area(
        &self,
        area: Trigger,
        panel: impl Fn(usize) -> Div,
        row: impl Fn(&Row, bool) -> Div,
        choose: impl Fn(&Selection, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let Trigger {
            element: area,
            disabled,
        } = area;
        if disabled && self.is_open() {
            self.close();
        }
        if !self.is_open() {
            self.host.place.set(Place::Point {
                at: Point::default(),
                rtl: self.rtl,
            });
        }
        let this = self.clone();
        let view = window.current_view();
        let send: SendEvent = Rc::new(move |event, window, cx| {
            let selected = this.send(event, window);
            cx.notify(view);
            if let Some(selection) = selected {
                if !this.is_open() {
                    this.host.give_back(window, cx);
                }
                choose(&selection, window, cx);
            }
        });
        let area = self.describe(area, window);
        let root = self
            .host
            .area(area, &send, !disabled, self.is_open(), window, cx);
        self.levels(root, &send, panel, row, window)
    }
}
