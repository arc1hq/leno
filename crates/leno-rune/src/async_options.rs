//! Options from a server or another slow place. Keep an [`AsyncOptions`] in app
//! state beside the model of the field, and pass it to the model's `poll`, such
//! as [`combobox::Model::poll`](crate::combobox::Model::poll), from the app's
//! poll hook. The model then loads what the field searches for, and more as the
//! end comes near.
//!
//! ```
//! use leno_rune::async_options::{AsyncOptions, Options, Page};
//! use leno_rune::combobox::{Input, Item, Model, Row};
//! use rune::Tx;
//!
//! struct App {
//!     people: AsyncOptions<String, String>,
//!     person: Model,
//! }
//!
//! fn init() -> App {
//!     App {
//!         // Runs off the main thread, so it can wait for a server.
//!         people: AsyncOptions::new(Options::default(), |query, page| {
//!             Ok(Page { items: vec![format!("{query} {page}")], has_more: page < 3 })
//!         }),
//!         person: Model::single(None, &[]),
//!     }
//! }
//!
//! fn rows(names: &[String]) -> Vec<Row<'_, String>> {
//!     names.iter().map(|name| Row::Item(Item::new(name.clone(), name))).collect()
//! }
//!
//! // Pass this to `Combobox::build`.
//! fn on_person(app: &mut App, input: Input<String>, tx: &mut Tx) {
//!     let rows = rows(&app.people.state().items);
//!     app.person.on("person", input, &rows, tx);
//! }
//!
//! // `AppSpec::setup` and `AppSpec::poll`.
//! fn setup(app: &mut App, waker: rune::Waker) {
//!     app.people.set_waker(waker);
//! }
//!
//! fn poll(app: &mut App, _: f64, tx: &mut Tx) -> bool {
//!     let changed = app.person.poll(&mut app.people, tx);
//!     if changed {
//!         on_person(app, Input::RowsChanged, tx);
//!     }
//!     changed
//! }
//! ```

use std::{
    cell::Cell,
    fmt,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
    sync::Arc,
};

use crate::scroll_area::ScrollArea;
use leno::Ms;
use leno::behavior::async_options::{AsyncOptions as Core, Effect, Input, NEAR_PIXELS, Request};
use rune::{El, Latest, LiveRegion, Tx, Waker, el};

pub use leno::behavior::async_options::{News, Notice, Options, Page, RETRY, State, Status};

type Answer<T, E> = Result<Page<T>, E>;
type Load<T, E> = Arc<dyn Fn(&str, usize) -> Answer<T, E> + Send + Sync>;

/// The options of one field.
pub struct AsyncOptions<T: Send + 'static, E: Send + 'static> {
    core: Core<T, E>,
    load: Load<T, E>,
    /// Without an answer, the loader panicked.
    answers: Latest<(Request, Option<Answer<T, E>>)>,
    changed: bool,
}

impl<T: Send + 'static, E: Send + 'static> fmt::Debug for AsyncOptions<T, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AsyncOptions")
            .field("notice", &self.notice())
            .finish_non_exhaustive()
    }
}

impl<T: Send + 'static, E: Send + 'static> AsyncOptions<T, E> {
    /// `load` gets the query and the page, the first of which is zero. It runs off
    /// the main thread. Nobody hears of an answer that came too late, and a
    /// request that has not started by then never runs. A panic in it counts as a
    /// failure, and leaves [`State::error`] empty.
    pub fn new(
        options: Options,
        load: impl Fn(&str, usize) -> Result<Page<T>, E> + Send + Sync + 'static,
    ) -> Self {
        let (core, effects) = Core::new(options);
        let mut this = Self {
            core,
            load: Arc::new(load),
            answers: Latest::default(),
            changed: false,
        };
        this.run(effects);
        this
    }

    /// Pass the waker from `AppSpec::setup`, so that an answer draws a frame.
    pub fn set_waker(&mut self, waker: Waker) {
        self.answers.set_waker(waker);
    }

    /// The options so far, and the error of a failed request.
    pub fn state(&self) -> &State<T, E> {
        self.core.state()
    }

    /// What to show besides the options.
    pub fn notice(&self) -> Notice {
        self.core.notice()
    }

    /// What to announce, each time the number changes.
    pub fn news(&self) -> Option<(u64, News)> {
        self.core.news()
    }

    /// Load the first page again, such as after the data changed.
    pub fn reload(&mut self, tx: &mut Tx) {
        self.on(Input::Reload, tx);
    }

    /// Ask again for the page that failed.
    pub fn retry(&mut self, tx: &mut Tx) {
        self.on(Input::Retry, tx);
    }

    /// Load the next page, such as from a button.
    pub fn load_more(&mut self, tx: &mut Tx) {
        self.on(Input::LoadMore, tx);
    }

    pub(crate) fn near_end(&mut self, tx: &mut Tx) {
        self.on(Input::NearEnd, tx);
    }

    /// Keep up with a field of your own. The models of comboboxes and palettes
    /// do this in their `poll`.
    pub fn follow(&mut self, open: bool, query: &str, tx: &mut Tx) {
        let effects = self.core.follow(open, query, now(tx));
        self.run(effects);
        self.schedule(tx);
    }

    /// Call this from the app's poll hook, unless the model of a field does.
    /// Returns whether the options or the notice changed.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        if let Some((id, answer)) = self.answers.take() {
            let input = match answer {
                Some(answer) => Input::Complete(id, answer),
                None => Input::Fail(id),
            };
            self.on(input, tx);
        }
        if self.core.wake_at().is_some_and(|due| now(tx) >= due) {
            self.on(Input::Wake, tx);
        }
        self.schedule(tx);
        let changed = std::mem::take(&mut self.changed);
        if changed {
            // Rows that fade and slide in after each pause in typing would flicker.
            tx.instant();
        }
        changed
    }

    fn on(&mut self, input: Input<'_, T, E>, tx: &mut Tx) {
        let effects = self.core.on(input, now(tx));
        self.run(effects);
        self.schedule(tx);
    }

    fn run(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Changed => self.changed = true,
                Effect::Abort(_) => self.answers.cancel(),
                Effect::Load { id, query, page } => {
                    let load = self.load.clone();
                    self.answers.request(query, move |query| {
                        // Rune would drop a request that panics without a word.
                        let answer = catch_unwind(AssertUnwindSafe(|| load(&query, page)));
                        (id, answer.ok())
                    });
                }
            }
        }
    }

    fn schedule(&self, tx: &mut Tx) {
        if let Some(due) = self.core.wake_at() {
            tx.wake_at(due.as_secs());
        }
    }
}

fn now(tx: &Tx) -> Ms {
    Ms::secs(tx.clock())
}

/// What a field and its list say to their source in `poll`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Link {
    /// The field was polled with a source.
    pub loads: bool,
    pub notice: Notice,
    pub news: Option<(u64, News)>,
    /// The highlight is near the end.
    pub near: bool,
    pub retry: bool,
    /// Where the last row ends in the window, once that moved.
    tail: Rc<Cell<Option<f32>>>,
}

impl Link {
    pub fn poll<T: Send + 'static, E: Send + 'static>(
        &mut self,
        open: bool,
        query: &str,
        area: &ScrollArea,
        source: &mut AsyncOptions<T, E>,
        tx: &mut Tx,
    ) -> bool {
        self.loads = true;
        source.follow(open, query, tx);
        if std::mem::take(&mut self.retry) {
            source.retry(tx);
        }
        let end = self.tail.take().zip(area.bottom());
        let seen = end.is_some_and(|(end, bottom)| end - bottom <= NEAR_PIXELS);
        if (std::mem::take(&mut self.near) || seen) && open {
            source.near_end(tx);
        }
        let changed = source.poll(tx);
        (self.notice, self.news) = if open {
            (source.notice(), source.news())
        } else {
            (Notice::None, None)
        };
        changed
    }

    /// An empty element to draw after the last of `count` rows in the list `id`.
    /// It tells when the end is in reach.
    pub fn tail(&self, id: &str, count: usize, area: &ScrollArea) -> El {
        let (tail, area) = (self.tail.clone(), area.clone());
        el().key(format!("{id}-tail-{count}"))
            .w_full()
            .a11y_hidden()
            .on_layout_any(move |[_, end, _, _], tx| {
                tx.live_only();
                // The viewport may be measured after this.
                if area
                    .bottom()
                    .is_none_or(|bottom| end - bottom <= NEAR_PIXELS)
                {
                    tail.set(Some(end));
                    tx.request_poll();
                }
            })
    }
}

/// Say `words` once to people who cannot see the list `id`. Draw this anywhere
/// while the list is open, with the number from [`AsyncOptions::news`].
pub fn announcement(id: &str, number: u64, words: impl Into<String>) -> El {
    el().key(format!("{id}-announcement-{number}"))
        .absolute(0.0, 0.0)
        .role("status")
        .label(words)
        .live_region(LiveRegion::Polite)
}
