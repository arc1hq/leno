use leno::behavior::choice;
use leno::behavior::listbox::Event as Moved;
use rune::Tx;

use super::{Choice, Effect, Event, Filter, Input, Listbox, Mode, Policy, Row, reveal_headed};
use crate::scroll_area::ScrollArea;

/// The choice and highlight of a standalone list with string keys. With one
/// choice, the arrow keys choose. With several, they move and Space chooses.
#[derive(Clone, Debug)]
pub struct Model {
    choice: Choice<String>,
    list: Listbox<String>,
    area: ScrollArea,
}

impl Model {
    pub fn single(chosen: Option<String>) -> Self {
        Self::new(Choice::single(chosen))
    }

    pub fn multiple(chosen: Vec<String>) -> Self {
        Self::new(Choice::multiple(chosen))
    }

    fn new(choice: Choice<String>) -> Self {
        Self {
            choice,
            list: Listbox::stopping(),
            area: ScrollArea::new(),
        }
    }

    /// Where the list is scrolled, for its viewport and bars.
    pub fn area(&self) -> &ScrollArea {
        &self.area
    }

    pub fn mode(&self) -> Mode {
        self.choice.mode()
    }

    pub fn chosen(&self) -> &[String] {
        self.choice.value()
    }

    pub fn is_chosen(&self, key: &str) -> bool {
        self.choice.is_chosen(key)
    }

    pub fn set(&mut self, chosen: Vec<String>) {
        self.choice.on(choice::Input::Set(chosen));
    }

    /// The row that keys act on, or the row under the pointer.
    pub fn highlight(&self) -> Option<&String> {
        self.list.held()
    }

    /// Apply an event and scroll the list with this `id` to a moved highlight.
    /// Returns true when the choice changed.
    pub fn on(
        &mut self,
        id: &str,
        event: Event<String>,
        rows: &[Row<'_, String>],
        tx: &mut Tx,
    ) -> bool {
        let shown = Filter::Off.apply(rows, "");
        let rows = shown.collection();
        match event {
            Event::Input(input, held) => {
                if matches!(input, Input::Nav(_)) && self.list.held().is_none() {
                    self.enter(&rows);
                }
                let update = self.list.select(
                    input,
                    &rows,
                    &mut self.choice,
                    Policy::default(),
                    held,
                    |_| true,
                );
                for effect in update.effects {
                    match effect {
                        Effect::Reveal(target) => reveal_headed(id, &target, tx),
                        Effect::Activate(_) => {}
                    }
                }
                update.selection_changed
            }
            Event::SelectAll => {
                let all = shown.selectable(None);
                self.choice.on(choice::Input::All(&all))
            }
            Event::Focus(true) => {
                if tx.focus_visible() && self.list.held().is_none() {
                    self.enter(&rows);
                    if self.list.held().is_none() {
                        self.list
                            .hold(rows.first().and_then(|at| rows.key(at)).cloned());
                    }
                    for effect in self.list.on(Input::Show, &rows) {
                        if let Effect::Reveal(target) = effect {
                            reveal_headed(id, &target, tx);
                        }
                    }
                }
                false
            }
            Event::Focus(false) => {
                self.list.update(Moved::Blur, &rows);
                false
            }
            Event::Edit(_) => false,
        }
    }

    /// Start from the first chosen row that can take the highlight.
    fn enter(&mut self, rows: &leno::behavior::collection::Collection<'_, String>) {
        let from = rows
            .items()
            .iter()
            .find(|item| item.enabled && self.choice.is_chosen(&item.key))
            .map(|item| item.key.clone());
        self.list.hold(from);
    }
}
