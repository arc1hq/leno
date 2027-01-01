// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
#![doc = include_str!("../../docs/async-options.md")]

use crate::Ms;
use crate::behavior::filter::{Item, Row};

/// How long a request runs before the list says so. Faster answers never show
/// a loading state.
pub const PATIENCE: Ms = Ms(150);
/// A highlight with no more than this many options after it is near the end.
pub const NEAR_OPTIONS: usize = 3;
/// Scrolling with no more than this many pixels left is near the end.
pub const NEAR_PIXELS: f32 = 80.0;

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

/// The key of the option that retries, for lists with keys of text.
pub const RETRY: &str = "leno:retry";

/// What a list shows besides its options. It changes only once there is
/// something new to say, so it never flickers while someone types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notice {
    #[default]
    None,
    /// The first page is taking a while. Options of the last query may still be there.
    Loading,
    /// The next page is taking a while.
    LoadingMore,
    /// The query has no options.
    Empty,
    /// The first page failed. Any options left are those of the last query.
    Failed,
    /// The next page failed. The options before it are good.
    FailedMore,
}

impl Notice {
    /// The rows to list. A failed list ends with `retry`, an option like any
    /// other, so that the arrow keys, Return and a press all reach it. Options
    /// of the last query are left out once their replacement failed.
    pub fn rows<'a, K>(self, mut rows: Vec<Row<'a, K>>, retry: Item<'a, K>) -> Vec<Row<'a, K>> {
        match self {
            Notice::None | Notice::Loading | Notice::LoadingMore | Notice::Empty => {}
            Notice::Failed => rows = vec![Row::Item(retry)],
            Notice::FailedMore => rows.push(Row::Item(retry)),
        }
        rows
    }
}

/// What to tell someone who cannot see the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Loading,
    /// How many options there are now.
    Results(usize),
    Empty,
    Failed,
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
    /// The highlight or the scrolling is near the end: see [`NEAR_OPTIONS`] and
    /// [`NEAR_PIXELS`]. Loads the next page, at most once, however often it is sent.
    NearEnd,
    /// Ask again for the page that failed.
    Retry,
    Cancel,
    Wake,
    Complete(Request, Result<Page<T>, E>),
    /// The request ended without an answer, such as when its loader crashed.
    Fail(Request),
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
    open: bool,
    /// The query has its first page.
    answered: bool,
    notice: Notice,
    /// When an unanswered request starts to show.
    patience: Option<Ms>,
    /// How many options there were when the end last asked for more.
    reached: Option<usize>,
    news: Option<News>,
    said: u64,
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
            open: false,
            answered: false,
            notice: Notice::None,
            patience: None,
            reached: None,
            news: None,
            said: 0,
        };
        let mut effects = Vec::new();
        if options.immediate {
            this.load(&mut effects, Ms::ZERO);
        }
        (this, effects)
    }

    pub fn state(&self) -> &State<T, E> {
        &self.state
    }

    /// When to send [`Input::Wake`].
    pub fn wake_at(&self) -> Option<Ms> {
        self.due.into_iter().chain(self.patience).min()
    }

    pub fn notice(&self) -> Notice {
        self.notice
    }

    /// The latest news, and a number that changes each time there is some.
    pub fn news(&self) -> Option<(u64, News)> {
        self.news.map(|news| (self.said, news))
    }

    /// Keep up with a field: whether its list is open and what it searches for.
    /// Opening loads the first page at once unless it is there already. Typing
    /// waits for a pause. Closing stops what is still loading.
    pub fn follow(&mut self, open: bool, query: &str, now: Ms) -> Vec<Effect> {
        let was_open = std::mem::replace(&mut self.open, open);
        if !open {
            if !was_open {
                return Vec::new();
            }
            self.news = None;
            return self.on(Input::Cancel, now);
        }
        let same = query == self.state.query;
        if same && (was_open || self.answered || self.state.status == Status::Loading) {
            return Vec::new();
        }
        if !was_open {
            // Options of an earlier search say nothing about this one.
            self.state.items.clear();
            self.state.has_more = false;
            self.notice = Notice::None;
            if query.trim().is_empty() {
                query.clone_into(&mut self.state.query);
                return self.on(Input::Reload, now);
            }
        }
        let input = Input::Query {
            text: query,
            reason: Reason::InputChange,
            composing: false,
        };
        self.on(input, now)
    }

    /// Whether [`Input::NearEnd`] would load another page.
    pub fn wants_more(&self) -> bool {
        self.state.status == Status::Idle
            && self.state.has_more
            && self.reached != Some(self.state.items.len())
    }

    fn cancel(&mut self, effects: &mut Vec<Effect>) {
        self.due = None;
        self.patience = None;
        self.reached = None;
        if let Some(id) = self.active.take() {
            effects.push(Effect::Abort(id));
        }
    }

    fn tell(&mut self, news: News) {
        self.news = Some(news);
        self.said = self.said.wrapping_add(1);
    }

    fn show_loading(&mut self) {
        let notice = if self.next_page == 0 {
            Notice::Loading
        } else {
            Notice::LoadingMore
        };
        if self.notice != notice {
            self.notice = notice;
            self.tell(News::Loading);
        }
    }

    fn prepare(&mut self, effects: &mut Vec<Effect>) -> bool {
        let query = self
            .state
            .query
            .trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'));
        let enough = query.encode_utf16().count() >= self.min_length;
        self.state.error = None;
        if self.next_page == 0 {
            self.answered = false;
            if matches!(self.notice, Notice::LoadingMore | Notice::FailedMore) {
                self.notice = Notice::None;
            }
        }
        if enough {
            self.state.status = Status::Loading;
        } else {
            self.state.status = Status::Idle;
            self.state.items.clear();
            self.state.has_more = false;
            self.notice = Notice::None;
            self.news = None;
        }
        effects.push(Effect::Changed);
        enough
    }

    fn load(&mut self, effects: &mut Vec<Effect>, now: Ms) {
        if self.prepare(effects) {
            self.serial = self.serial.wrapping_add(1);
            let id = Request(self.serial);
            self.active = Some(id);
            self.patience = Some(now.after(PATIENCE));
            effects.push(Effect::Load {
                id,
                query: self.state.query.clone(),
                page: self.next_page,
            });
        }
    }

    fn near_end(&mut self, effects: &mut Vec<Effect>, now: Ms) {
        if self.wants_more() {
            self.reached = Some(self.state.items.len());
            self.load(effects, now);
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
                self.load(&mut effects, now);
            }
            Input::LoadMore => {
                if self.state.status != Status::Loading && self.state.has_more {
                    self.load(&mut effects, now);
                }
            }
            Input::NearEnd => self.near_end(&mut effects, now),
            Input::Retry => {
                if self.state.status == Status::Error {
                    if self.next_page == 0 {
                        self.state.items.clear();
                    }
                    self.load(&mut effects, now);
                    // Someone asked for this, so it shows at once.
                    if self.active.is_some() {
                        self.patience = None;
                        self.show_loading();
                    }
                }
            }
            Input::Cancel => {
                self.cancel(&mut effects);
                if self.state.status == Status::Loading {
                    self.state.status = Status::Idle;
                    self.notice = Notice::None;
                    effects.push(Effect::Changed);
                }
            }
            Input::Wake => {
                if self.due.is_some_and(|due| now >= due) {
                    self.due = None;
                    self.load(&mut effects, now);
                }
                if self.patience.is_some_and(|due| now >= due) {
                    self.patience = None;
                    self.show_loading();
                    effects.push(Effect::Changed);
                }
            }
            Input::Complete(id, result) => {
                if self.active != Some(id) {
                    return effects;
                }
                self.active = None;
                self.complete(result);
                effects.push(Effect::Changed);
            }
            Input::Fail(id) => {
                if self.active == Some(id) {
                    self.active = None;
                    self.fail(None);
                    effects.push(Effect::Changed);
                }
            }
        }
        effects
    }

    fn complete(&mut self, result: Result<Page<T>, E>) {
        self.patience = None;
        let first = self.next_page == 0;
        match result {
            Ok(page) => {
                if first {
                    self.state.items = page.items;
                } else {
                    self.state.items.extend(page.items);
                }
                self.next_page = self.next_page.saturating_add(1);
                self.state.has_more = page.has_more;
                self.state.status = Status::Idle;
                self.answered = true;
                let count = self.state.items.len();
                // Every option of an empty field is not a result to count, unless
                // someone was told to wait for it.
                let waited = matches!(self.notice, Notice::Loading | Notice::LoadingMore);
                self.notice = Notice::None;
                if count == 0 {
                    self.notice = Notice::Empty;
                    self.tell(News::Empty);
                } else if waited || !first || !self.state.query.trim().is_empty() {
                    self.tell(News::Results(count));
                } else {
                    self.news = None;
                }
            }
            Err(error) => self.fail(Some(error)),
        }
    }

    fn fail(&mut self, error: Option<E>) {
        self.patience = None;
        self.state.status = Status::Error;
        self.state.error = error;
        self.notice = if self.next_page == 0 {
            Notice::Failed
        } else {
            Notice::FailedMore
        };
        self.tell(News::Failed);
    }
}

#[cfg(test)]
mod tests;
