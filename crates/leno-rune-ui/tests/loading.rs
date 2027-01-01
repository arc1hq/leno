//! Combobox, Autocomplete and Command over options that load from elsewhere.

use std::{
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use leno_rune::async_options::{AsyncOptions, Notice, Options, Page, Reply, Status};
use leno_rune_ui::{
    Autocomplete, Combobox, Command, CommandDialog, autocomplete, combobox,
    command::{self, Palette},
    listbox::{Item, Row},
    theme,
};
use rune::{Cx, El, Env, Key, Runtime, Tx, col};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Combobox,
    Autocomplete,
    Command,
    Palette,
}

/// A server with forty rows, twenty a page. Each request waits until the test
/// lets it answer.
#[derive(Default)]
struct Server {
    asked: Vec<String>,
    permits: usize,
    fails: bool,
    crashes: bool,
}

#[derive(Clone, Default)]
struct Shared(Arc<(Mutex<Server>, Condvar)>);

impl Shared {
    fn get(&self) -> MutexGuard<'_, Server> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load(&self, query: &str, page: usize) -> Result<Page<String>, &'static str> {
        let mut server = self.get();
        server.asked.push(format!("{query}#{page}"));
        let wait = Duration::from_secs(20);
        let (mut server, _) = self
            .0
            .1
            .wait_timeout_while(server, wait, |server| server.permits == 0)
            .unwrap_or_else(PoisonError::into_inner);
        server.permits = server.permits.saturating_sub(1);
        assert!(!server.crashes, "the loader crashes, as this test wants");
        if server.fails {
            return Err("offline");
        }
        let rows = (0..40).map(|at| format!("Row {at}"));
        let rows: Vec<_> = rows.filter(|row| row.contains(query)).collect();
        Ok(Page {
            items: rows.iter().skip(page * 20).take(20).cloned().collect(),
            has_more: rows.len() > (page + 1) * 20,
        })
    }
}

struct App {
    kind: Kind,
    found: AsyncOptions<String, &'static str>,
    combobox: combobox::Model,
    free: autocomplete::Model,
    command: command::Model,
    palette: Palette,
    log: Vec<String>,
}

fn rows(names: &[String]) -> Vec<Row<'_, String>> {
    let item = |name: &String| Row::Item(Item::new(name.clone(), &*Box::leak(name.clone().into())));
    names.iter().map(item).collect()
}

fn items(names: &[String]) -> Vec<command::Item<'_>> {
    let item = |name: &String| {
        let label: &'static str = Box::leak(name.clone().into());
        command::Item::new(name.clone(), label)
    };
    names.iter().map(item).collect()
}

impl App {
    fn take(&mut self, input: combobox::Input<String>, tx: &mut Tx) {
        let rows = rows(&self.found.state().items);
        if self.kind == Kind::Autocomplete {
            self.free.on("field", input, &rows, tx);
        } else if self.combobox.on("field", input, &rows, tx) {
            self.log.push(self.combobox.chosen().join(","));
        }
    }

    fn run(&mut self, input: command::Input<String>, tx: &mut Tx) {
        let items = items(&self.found.state().items);
        let ran = if self.kind == Kind::Palette {
            self.palette.on(input, &items, tx)
        } else {
            self.command.on("field", input, &items, tx)
        };
        self.log.extend(ran);
    }

    fn poll(&mut self, tx: &mut Tx) -> bool {
        let changed = match self.kind {
            Kind::Combobox => self.combobox.poll(&mut self.found, tx),
            Kind::Autocomplete => self.free.poll(&mut self.found, tx),
            Kind::Command => self.command.poll(&mut self.found, tx),
            Kind::Palette => self.palette.poll(&mut self.found, tx),
        };
        if changed {
            match self.kind {
                Kind::Combobox | Kind::Autocomplete => self.take(combobox::Input::RowsChanged, tx),
                Kind::Command | Kind::Palette => self.run(command::Input::RowsChanged, tx),
            }
        }
        changed
    }
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let theme = theme(false).with_motion_scale(0.0);
    let found = &s.found.state().items;
    let command = || Command::new("field", "Rows").failed("No connection", "Retry");
    let field = match s.kind {
        Kind::Combobox => Combobox::new("field", "Rows")
            .failed("No connection", "Retry")
            .build(
                theme,
                &s.combobox,
                &rows(found),
                |s: &mut App| &mut s.combobox,
                App::take,
            ),
        Kind::Autocomplete => Autocomplete::new("field", "Rows").build(
            theme,
            &s.free,
            &rows(found),
            |s: &mut App| &mut s.free,
            App::take,
        ),
        Kind::Command => command().build(
            theme,
            &s.command,
            &items(found),
            |s: &mut App| &mut s.command,
            App::run,
        ),
        Kind::Palette => CommandDialog::new(command()).build(
            theme,
            &s.palette,
            &items(found),
            |s: &mut App| &mut s.palette,
            App::run,
        ),
    };
    leno_rune::overlay::root(col().w_full().h_full().padding(20.0).child(field))
}

struct Test {
    rt: Runtime<App>,
    server: Shared,
}

impl Test {
    fn new(kind: Kind) -> Self {
        let server = Shared::default();
        let loads = server.clone();
        let app = App {
            kind,
            found: AsyncOptions::new(Options::default(), move |query, page| {
                loads.load(query, page)
            }),
            combobox: combobox::Model::single(None, &[]),
            free: autocomplete::Model::default(),
            command: command::Model::new(),
            palette: Palette::new("field"),
            log: Vec::new(),
        };
        let mut rt = Runtime::new(app, view, (400.0, 600.0), Env::default());
        rt.poll = Some(|s, _, tx| s.poll(tx));
        let mut test = Self { rt, server };
        test.wait(0.0);
        if kind != Kind::Palette {
            test.rt.update(|_, tx| tx.focus("field", true));
            test.wait(0.0);
        }
        test
    }

    fn wait(&mut self, seconds: f64) {
        self.rt.frame(seconds);
        for _ in 0..4 {
            self.rt.frame(0.0);
        }
    }

    fn key(&mut self, key: Key) {
        self.rt.key(key.into());
        self.wait(0.0);
    }

    fn write(&mut self, text: &str) {
        self.rt.key(Key::Text(text.into()).into());
        self.wait(0.0);
    }

    /// The requests that started since the last time, of which there are `count`.
    fn asked(&mut self, count: usize) -> Vec<String> {
        let started = Instant::now();
        while self.server.get().asked.len() < count && started.elapsed().as_secs() < 10 {
            std::thread::sleep(Duration::from_millis(1));
        }
        if count == 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        let asked = std::mem::take(&mut self.server.get().asked);
        assert_eq!(asked.len(), count, "{asked:?}");
        asked
    }

    /// Let one request answer.
    fn answer(&mut self) {
        self.server.get().permits += 1;
        self.server.0.1.notify_all();
        let started = Instant::now();
        while self.rt.state.found.state().status == Status::Loading {
            assert!(started.elapsed().as_secs() < 10, "no answer came");
            std::thread::sleep(Duration::from_millis(1));
            self.rt.frame(0.0);
        }
        self.wait(0.0);
    }

    fn has(&self, key: &str) -> bool {
        self.rt.presented(key).is_some()
    }

    fn option(&self, name: &str) -> bool {
        self.has(&format!("field-option-{name}"))
    }

    fn lit(&self) -> String {
        let s = &self.rt.state;
        let items = items(&s.found.state().items);
        let lit = match s.kind {
            Kind::Combobox => s.combobox.highlight().cloned(),
            Kind::Autocomplete => s.free.highlight().cloned(),
            Kind::Command => s.command.highlight(&items),
            Kind::Palette => s.palette.model().highlight(&items),
        };
        lit.unwrap_or_default()
    }

    fn notice(&self) -> Notice {
        self.rt.state.found.notice()
    }

    fn scroll(&mut self, to: f32) {
        self.rt
            .update(move |_, tx| tx.scroll_to_y("field-list", to));
        self.wait(0.0);
    }

    /// What a screen reader was told last.
    fn said(&self) -> String {
        let tree = self.rt.accessibility_tree();
        let live = tree.nodes.iter().filter(|(_, node)| node.live().is_some());
        let said: Vec<_> = live.filter_map(|(_, node)| node.label()).collect();
        assert!(said.len() < 2, "{said:?}");
        said.concat()
    }
}

#[test]
fn a_fast_answer_opens_the_list_with_its_options_and_nothing_before() {
    let mut app = Test::new(Kind::Combobox);
    app.asked(0);
    app.key(Key::Down);
    assert_eq!(app.asked(1), ["#0"]);
    app.wait(0.149);
    assert!(!app.has("field-list"));
    app.answer();
    assert!(app.option("Row 0") && !app.has("field-loading"));
    assert_eq!(app.lit(), "Row 0");
    assert_eq!(app.said(), "");
}

#[test]
fn a_slow_answer_shows_and_announces_loading() {
    for kind in [Kind::Combobox, Kind::Command] {
        let mut app = Test::new(kind);
        if kind == Kind::Combobox {
            app.key(Key::Down);
        }
        app.asked(1);
        assert!(!app.has("field-loading"));
        app.wait(0.15);
        assert!(app.has("field-loading"));
        assert_eq!(app.said(), "Loading");
        app.answer();
        assert!(app.option("Row 0") && !app.has("field-loading"));
        assert_eq!(app.said(), "20 results");
    }
}

#[test]
fn typing_waits_for_a_pause_and_drops_stale_answers() {
    let mut app = Test::new(Kind::Combobox);
    app.key(Key::Down);
    app.asked(1);
    app.answer();
    app.write("3");
    app.wait(0.2);
    assert_eq!(app.asked(1), ["3#0"]);
    app.write("9");
    app.server.get().permits += 1;
    app.server.0.1.notify_all();
    app.wait(0.15);
    app.asked(0);
    assert!(app.option("Row 0"), "old options stay");
    app.wait(0.05);
    assert_eq!(app.asked(1), ["39#0"]);
    app.answer();
    assert!(app.option("Row 39") && !app.option("Row 0"));
    app.key(Key::Enter);
    assert_eq!(app.rt.state.log, ["Row 39"]);
    assert_eq!(app.rt.state.combobox.text(), "Row 39");

    // The next time starts over, and never with the options of that search.
    app.key(Key::Down);
    assert_eq!(app.asked(1), ["#0"]);
    assert!(!app.has("field-list"));
    app.answer();
    assert!(app.option("Row 0"));
}

#[test]
fn an_empty_answer_says_so_and_the_message_holds_until_the_next() {
    let mut app = Test::new(Kind::Combobox);
    app.key(Key::Down);
    app.asked(1);
    app.write("x");
    app.wait(0.2);
    app.asked(1);
    app.server.get().permits += 1;
    app.answer();
    assert!(app.has("field-list"));
    assert_eq!(app.said(), "No matches");
    app.write("y");
    app.wait(0.2);
    app.asked(1);
    assert!(app.has("field-list"), "nothing flickers in between");

    let mut app = Test::new(Kind::Autocomplete);
    app.write("x");
    app.wait(0.2);
    app.asked(1);
    app.answer();
    assert!(!app.has("field-list"));
    assert_eq!(app.said(), "No results");
}

#[test]
fn the_end_loads_each_page_once() {
    for kind in [Kind::Combobox, Kind::Command] {
        let mut app = Test::new(kind);
        if kind == Kind::Combobox {
            app.key(Key::Down);
        }
        assert_eq!(app.asked(1), ["#0"]);
        app.answer();
        for _ in 0..8 {
            app.key(Key::Down);
        }
        app.asked(0);
        for _ in 0..10 {
            app.key(Key::Down);
        }
        assert_eq!(app.asked(1), ["#1"]);
        app.scroll(5000.0);
        app.wait(0.15);
        assert_eq!(app.notice(), Notice::LoadingMore);
        assert!(app.has("field-loading"));
        app.answer();
        assert_eq!(app.lit(), "Row 18", "the highlight stays");
        app.scroll(5000.0);
        app.wait(1.0);
        app.asked(0);
        assert_eq!(app.said(), "40 results");
    }
}

#[test]
fn scrolling_to_the_end_loads_more_without_the_keyboard() {
    for kind in [Kind::Combobox, Kind::Palette] {
        let mut app = Test::new(kind);
        if kind == Kind::Palette {
            app.asked(0);
            app.rt.update(|s, tx| s.palette.open(tx));
            app.wait(0.0);
        } else {
            app.key(Key::Down);
        }
        assert_eq!(app.asked(1), ["#0"]);
        app.answer();
        app.scroll(40.0);
        app.asked(0);
        app.scroll(5000.0);
        assert_eq!(app.asked(1), ["#1"]);
        app.answer();
        assert!(app.option("Row 39"));
        app.asked(0);
    }
}

#[test]
fn a_failed_list_retries_from_the_keyboard_and_the_pointer() {
    for kind in [Kind::Combobox, Kind::Command, Kind::Palette] {
        let mut app = Test::new(kind);
        app.server.get().fails = true;
        match kind {
            Kind::Palette => {
                app.rt.update(|s, tx| s.palette.open(tx));
                app.wait(0.0);
            }
            Kind::Combobox => app.key(Key::Down),
            Kind::Command | Kind::Autocomplete => {}
        }
        app.asked(1);
        app.answer();
        assert_eq!(app.notice(), Notice::Failed);
        assert_eq!(app.lit(), "leno:retry");
        assert_eq!(app.said(), "No connection");
        app.key(Key::Enter);
        app.asked(1);
        assert!(app.has("field-loading"), "a retry answers at once");
        app.answer();
        assert_eq!(app.notice(), Notice::Failed);

        app.server.get().fails = false;
        let found = app.rt.presented("field-option-leno:retry");
        let ([x, y, w, h], ..) = found.unwrap_or_default();
        app.rt.pointer_down(x + w / 2.0, y + h / 2.0);
        app.rt.pointer_up(x + w / 2.0, y + h / 2.0);
        app.wait(0.0);
        app.asked(1);
        app.answer();
        assert_eq!(app.lit(), "Row 0");
        assert_eq!(app.rt.state.log.len(), 0);
    }
}

#[test]
fn a_loader_that_panics_counts_as_a_failure() {
    let mut app = Test::new(Kind::Combobox);
    app.server.get().crashes = true;
    app.key(Key::Down);
    app.asked(1);
    app.answer();
    assert_eq!(app.notice(), Notice::Failed);
    assert_eq!(app.rt.state.found.state().error, None);
    assert_eq!(app.said(), "No connection");
    app.server.get().crashes = false;
    app.key(Key::Enter);
    app.asked(1);
    app.answer();
    assert_eq!(app.lit(), "Row 0");
}

#[test]
fn a_failed_page_keeps_the_options_and_the_place() {
    for kind in [Kind::Combobox, Kind::Command, Kind::Autocomplete] {
        let mut app = Test::new(kind);
        match kind {
            Kind::Autocomplete => {
                app.write("R");
                app.wait(0.2);
            }
            Kind::Combobox => app.key(Key::Down),
            Kind::Command | Kind::Palette => {}
        }
        app.asked(1);
        app.answer();
        app.server.get().fails = true;
        app.scroll(5000.0);
        app.asked(1);
        app.answer();
        assert_eq!(app.notice(), Notice::FailedMore);
        app.scroll(0.0);
        app.scroll(5000.0);
        app.wait(1.0);
        app.asked(0);
        assert!(app.option("leno:retry") && app.option("Row 19"));
        app.server.get().fails = false;
        for _ in 0..30 {
            if app.lit() != "leno:retry" {
                app.key(Key::Down);
            }
        }
        app.key(Key::Enter);
        app.asked(1);
        assert_eq!(app.lit(), "Row 19");
        app.answer();
        assert_eq!(app.lit(), "Row 19");
        app.key(Key::Down);
        assert_eq!(app.lit(), "Row 20");
    }
}

#[test]
fn closing_stops_what_is_loading() {
    for kind in [Kind::Combobox, Kind::Palette] {
        let mut app = Test::new(kind);
        if kind == Kind::Palette {
            app.rt.update(|s, tx| s.palette.open(tx));
            app.wait(0.0);
        } else {
            app.key(Key::Down);
        }
        app.asked(1);
        app.key(Key::Escape);
        assert_eq!(app.rt.state.found.state().status, Status::Idle);
        app.server.get().permits += 1;
        app.server.0.1.notify_all();
        std::thread::sleep(Duration::from_millis(20));
        app.wait(0.0);
        assert_eq!(app.rt.state.found.state().items.len(), 0);
    }
}

#[test]
fn a_source_can_answer_later_by_itself() {
    type Waiting = Arc<Mutex<Vec<(String, Reply<String, &'static str>)>>>;
    let (waiting, woken) = (Waiting::default(), Arc::new(Mutex::new(0)));
    let (asks, wakes) = (waiting.clone(), woken.clone());
    let mut test = Test::new(Kind::Combobox);
    let mut found = AsyncOptions::with_reply(Options::default(), move |query, page, reply| {
        asks.lock()
            .unwrap()
            .push((format!("{query}#{page}"), reply));
    });
    found.set_waker(Arc::new(move || *wakes.lock().unwrap() += 1));
    test.rt.state.found = found;
    let next = || waiting.lock().unwrap().remove(0);
    let page = |name: &str| {
        Ok(Page {
            items: vec![name.to_owned()],
            has_more: false,
        })
    };

    test.key(Key::Down);
    let (asked, slow) = next();
    assert_eq!(asked, "#0");
    test.wait(1.0);
    assert_eq!(test.notice(), Notice::Loading);

    // Another thread may answer, and too late is as good as never.
    test.write("b");
    test.wait(1.0);
    let (asked, reply) = next();
    assert_eq!(asked, "b#0");
    slow.send(page("Late"));
    test.wait(0.0);
    assert!(!test.option("Late"));
    std::thread::spawn(move || reply.send(page("Bea")))
        .join()
        .unwrap();
    assert_eq!(*woken.lock().unwrap(), 2);
    test.wait(0.0);
    assert!(test.option("Bea"));

    // A request that gives up counts as failed, and can be asked again.
    test.write("c");
    test.wait(1.0);
    drop(next());
    test.wait(0.0);
    assert_eq!(test.rt.state.found.state().status, Status::Error);
}
