//! Options from a server or another slow place. Keep an [`Entity<AsyncOptions>`]
//! in the view and hand it to [`Combobox::set_source`] or [`Command::set_source`],
//! which then load what the field searches for and more as the end comes near.
//! Draw the options in [`AsyncOptions::state`].
//!
//! ```
//! use gpui::{App, AppContext, Entity};
//! use leno_gpui::async_options::{AsyncOptions, Options, Page};
//!
//! async fn search(query: String, page: usize) -> Result<Page<String>, String> {
//!     Ok(Page { items: vec![format!("{query} {page}")], has_more: page < 3 })
//! }
//!
//! fn people(cx: &mut App) -> Entity<AsyncOptions<String, String>> {
//!     cx.new(|cx| {
//!         AsyncOptions::new(Options::default(), cx, |ask, cx| {
//!             // Dropping the task of a stale request cancels it.
//!             cx.background_executor().spawn(search(ask.query, ask.page))
//!         })
//!     })
//! }
//! ```
//!
//! [`Combobox::set_source`]: crate::combobox::Combobox::set_source
//! [`Command::set_source`]: crate::command::Command::set_source

use std::{pin::Pin, rc::Rc, time::Duration};

use gpui::{
    App, Context, Entity, Role, SharedString, Task, accesskit::Live, canvas, div, prelude::*,
};
pub use leno::behavior::async_options::{News, Notice, Options, Page, RETRY, State, Status};
use leno::{
    Ms,
    behavior::{
        async_options::{AsyncOptions as Core, Effect, Input, NEAR_PIXELS},
        roving::Orientation,
    },
};
use web_time::Instant;

use crate::scroll_area::ScrollArea;

/// What to load: the options that match `query`, and which page of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub query: String,
    /// The first page is zero.
    pub page: usize,
}

type Answer<T, E> = Pin<Box<dyn Future<Output = Result<Page<T>, E>>>>;
type Load<T, E> = Rc<dyn Fn(Ask, &mut App) -> Answer<T, E>>;

/// Model for the options of one field.
pub struct AsyncOptions<T, E> {
    core: Core<T, E>,
    load: Load<T, E>,
    /// Dropping it cancels the request.
    request: Option<Task<()>>,
    timer: Option<(Ms, Task<()>)>,
    origin: Instant,
}

impl<T: 'static, E: 'static> AsyncOptions<T, E> {
    /// `load` starts a request. Its future runs until it answers or until nobody
    /// needs the answer any more, and is then dropped.
    pub fn new<F>(
        options: Options,
        cx: &mut Context<Self>,
        load: impl Fn(Ask, &mut App) -> F + 'static,
    ) -> Self
    where
        F: Future<Output = Result<Page<T>, E>> + 'static,
    {
        let (core, effects) = Core::new(options);
        let mut this = Self {
            core,
            load: Rc::new(move |ask, cx| Box::pin(load(ask, cx))),
            request: None,
            timer: None,
            origin: cx.background_executor().now(),
        };
        this.run(effects, cx);
        this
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
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.on(Input::Reload, cx);
    }

    /// Ask again for the page that failed.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.on(Input::Retry, cx);
    }

    /// Load the next page, such as from a button.
    pub fn load_more(&mut self, cx: &mut Context<Self>) {
        self.on(Input::LoadMore, cx);
    }

    /// Keep up with a field of your own. Comboboxes and palettes do this
    /// themselves.
    pub fn follow(&mut self, open: bool, query: &str, cx: &mut Context<Self>) {
        let effects = self.core.follow(open, query, self.now(cx));
        self.run(effects, cx);
    }

    fn now(&self, cx: &App) -> Ms {
        let now = cx.background_executor().now();
        Ms::secs(now.saturating_duration_since(self.origin).as_secs_f64())
    }

    fn on(&mut self, input: Input<'_, T, E>, cx: &mut Context<Self>) {
        let effects = self.core.on(input, self.now(cx));
        self.run(effects, cx);
    }

    fn run(&mut self, effects: Vec<Effect>, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                Effect::Changed => cx.notify(),
                Effect::Abort(_) => self.request = None,
                Effect::Load { id, query, page } => {
                    let load = self.load.clone();
                    // The app may read this model while it starts the request.
                    self.request = Some(cx.spawn(async move |this, cx| {
                        let answer = cx.update(|cx| load(Ask { query, page }, cx)).await;
                        this.update(cx, |this, cx| this.on(Input::Complete(id, answer), cx))
                            .ok();
                    }));
                }
            }
        }
        self.schedule(cx);
    }

    fn schedule(&mut self, cx: &mut Context<Self>) {
        let due = self.core.wake_at();
        if self.timer.as_ref().map(|(at, _)| *at) == due {
            return;
        }
        let now = self.now(cx);
        self.timer = due.map(|due| {
            // Never zero, so a rounded clock cannot make this spin.
            let delay = Duration::from(due.since(now)).max(Duration::from_millis(1));
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(delay).await;
                this.update(cx, |this, cx| {
                    let fired = this.timer.take();
                    this.on(Input::Wake, cx);
                    drop(fired);
                })
                .ok();
            });
            (due, task)
        });
    }
}

/// [`AsyncOptions`] of any type, as the fields see them.
pub(crate) trait Source {
    fn follow(&self, open: bool, query: &str, cx: &mut App);
    fn near_end(&self, cx: &mut App);
    fn retry(&self, cx: &mut App);
    fn wants_more(&self, cx: &App) -> bool;
    fn notice(&self, cx: &App) -> Notice;
    fn news(&self, cx: &App) -> Option<(u64, News)>;
}

impl<T: 'static, E: 'static> Source for Entity<AsyncOptions<T, E>> {
    fn follow(&self, open: bool, query: &str, cx: &mut App) {
        self.update(cx, |this, cx| this.follow(open, query, cx));
    }

    fn near_end(&self, cx: &mut App) {
        self.update(cx, |this, cx| this.on(Input::NearEnd, cx));
    }

    fn retry(&self, cx: &mut App) {
        self.update(cx, AsyncOptions::retry);
    }

    fn wants_more(&self, cx: &App) -> bool {
        self.read(cx).core.wants_more()
    }

    fn notice(&self, cx: &App) -> Notice {
        self.read(cx).notice()
    }

    fn news(&self, cx: &App) -> Option<(u64, News)> {
        self.read(cx).news()
    }
}

/// Load more once the view is drawn with little left below it. Put this beside
/// the list.
pub(crate) fn tail(
    source: &Rc<dyn Source>,
    area: &ScrollArea,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    if !source.wants_more(cx) {
        return None;
    }
    let (source, area) = (source.clone(), area.clone());
    let check = move |_, window: &mut gpui::Window, cx: &mut App| {
        // The size of the view is known once the frame is.
        window.defer(cx, move |_, cx| {
            let drawn = !area.handle().bounds().is_empty();
            let left = area.bar(Orientation::Vertical).reach() - area.offset(Orientation::Vertical);
            if drawn && left <= NEAR_PIXELS {
                source.near_end(cx);
            }
        });
    };
    Some(canvas(check, |_, (), _, _| {}).absolute().size_0())
}

/// Say `words` once to people who cannot see the list. Put this anywhere in the
/// view while the list is open, with the number from [`AsyncOptions::news`].
pub fn announcement(number: u64, words: impl Into<SharedString>) -> impl IntoElement {
    let words = words.into();
    div()
        .id(("announcement", number))
        .absolute()
        .role(Role::Status)
        .aria_label(words.clone())
        .aria_value(words)
        .a11y_synthetic_children(|tree| tree.parent_node().set_live(Live::Polite))
}
