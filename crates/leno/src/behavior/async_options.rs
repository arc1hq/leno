// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/async-options.md")]

use crate::Ms;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub query: String,
    pub debounce: Ms,
    pub immediate: bool,
    pub min_length: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            query: String::new(),
            debounce: Ms(200),
            immediate: false,
            min_length: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Loading,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State<T, E> {
    pub query: String,
    pub items: Vec<T>,
    pub status: Status,
    pub error: Option<E>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub has_more: bool,
}

impl<T> From<Vec<T>> for Page<T> {
    fn from(items: Vec<T>) -> Self {
        Self {
            items,
            has_more: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Request(u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Changed,
    Load {
        id: Request,
        query: String,
        page: usize,
    },
    Abort(Request),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    InputChange,
    Imperative,
    ListNavigation,
    ItemPress,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input<'a, T, E> {
    Query {
        text: &'a str,
        reason: Reason,
        composing: bool,
    },
    Reload,
    LoadMore,
    Cancel,
    Wake,
    Complete(Request, Result<Page<T>, E>),
}

#[derive(Debug)]
pub struct AsyncOptions<T, E = String> {
    state: State<T, E>,
    debounce: Ms,
    min_length: usize,
    due: Option<Ms>,
    serial: u64,
    active: Option<Request>,
    next_page: usize,
}

impl<T, E> AsyncOptions<T, E> {
    pub fn new(options: Options) -> (Self, Vec<Effect>) {
        let mut this = Self {
            state: State {
                query: options.query,
                items: Vec::new(),
                status: Status::Idle,
                error: None,
                has_more: false,
            },
            debounce: options.debounce,
            min_length: options.min_length,
            due: None,
            serial: 0,
            active: None,
            next_page: 0,
        };
        let mut effects = Vec::new();
        if options.immediate {
            this.load(&mut effects);
        }
        (this, effects)
    }

    pub fn state(&self) -> &State<T, E> {
        &self.state
    }

    pub fn wake_at(&self) -> Option<Ms> {
        self.due
    }

    fn cancel(&mut self, effects: &mut Vec<Effect>) {
        self.due = None;
        if let Some(id) = self.active.take() {
            effects.push(Effect::Abort(id));
        }
    }

    fn prepare(&mut self, effects: &mut Vec<Effect>) -> bool {
        let query = self
            .state
            .query
            .trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'));
        let enough = query.encode_utf16().count() >= self.min_length;
        self.state.error = None;
        if enough {
            self.state.status = Status::Loading;
        } else {
            self.state.status = Status::Idle;
            self.state.items.clear();
            self.state.has_more = false;
        }
        effects.push(Effect::Changed);
        enough
    }

    fn load(&mut self, effects: &mut Vec<Effect>) {
        if self.prepare(effects) {
            self.serial = self.serial.wrapping_add(1);
            let id = Request(self.serial);
            self.active = Some(id);
            effects.push(Effect::Load {
                id,
                query: self.state.query.clone(),
                page: self.next_page,
            });
        }
    }

    pub fn on(&mut self, input: Input<'_, T, E>, now: Ms) -> Vec<Effect> {
        let mut effects = Vec::new();
        match input {
            Input::Query {
                text,
                reason,
                composing,
            } => {
                let query = match reason {
                    Reason::InputChange | Reason::Imperative | Reason::ListNavigation => text,
                    Reason::ItemPress | Reason::Close => "",
                };
                if composing || (self.state.query == query && self.state.status == Status::Loading)
                {
                    return effects;
                }
                self.cancel(&mut effects);
                query.clone_into(&mut self.state.query);
                self.next_page = 0;
                if self.prepare(&mut effects) {
                    self.due = Some(now.after(self.debounce));
                }
            }
            Input::Reload => {
                self.cancel(&mut effects);
                self.next_page = 0;
                self.load(&mut effects);
            }
            Input::LoadMore => {
                if self.state.status != Status::Loading && self.state.has_more {
                    self.load(&mut effects);
                }
            }
            Input::Cancel => {
                self.cancel(&mut effects);
                if self.state.status == Status::Loading {
                    self.state.status = Status::Idle;
                    effects.push(Effect::Changed);
                }
            }
            Input::Wake => {
                if self.due.is_some_and(|due| now >= due) {
                    self.due = None;
                    self.load(&mut effects);
                }
            }
            Input::Complete(id, result) => {
                if self.active != Some(id) {
                    return effects;
                }
                self.active = None;
                match result {
                    Ok(page) => {
                        if self.next_page == 0 {
                            self.state.items = page.items;
                        } else {
                            self.state.items.extend(page.items);
                        }
                        self.next_page = self.next_page.saturating_add(1);
                        self.state.has_more = page.has_more;
                        self.state.status = Status::Idle;
                    }
                    Err(error) => {
                        self.state.status = Status::Error;
                        self.state.error = Some(error);
                    }
                }
                effects.push(Effect::Changed);
            }
        }
        effects
    }
}

#[cfg(test)]
mod tests;
