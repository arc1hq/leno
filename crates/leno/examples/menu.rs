#![expect(clippy::print_stdout, reason = "the example draws its menu as text")]

use std::error::Error;

use leno::behavior::listbox::Input as List;
use leno::behavior::roving::Nav;
use leno::pattern::menu::{Act, Input, Kind, Menu, Opened, Row};
use leno::{Ms, Reason};

const SHOW_DETAILS: usize = 3;
const KEY_GAP: Ms = Ms(1_000);
const SCRIPT: [&str; 9] = [
    "down", "right", "down", "left", "s", "enter", "up", "enter", "enter",
];

struct Host {
    menu: Menu,
    details: bool,
    chosen: Option<String>,
}

impl Host {
    fn new() -> Host {
        Host {
            menu: Menu::below("actions", Opened::First),
            details: false,
            chosen: None,
        }
    }

    fn rows(&self) -> Vec<Row> {
        vec![
            Row::item("Rename"),
            Row::submenu("Export", vec![Row::item("Markdown"), Row::item("PDF")]),
            Row::separator(),
            Row::checkbox("Show details", self.details),
            Row::item("Archive").enabled(false),
        ]
    }

    fn press(&mut self, key: &str, now: Ms) -> Result<(), Box<dyn Error>> {
        let rows = self.rows();
        let depth = self.menu.keyed();
        if key == "escape" && depth == 0 {
            self.menu.close(Reason::EscapeKey);
            return Ok(());
        }
        let input = input(key, depth, now).ok_or_else(|| format!("unknown key: {key}"))?;
        for act in self.menu.on(input, &rows, &[]) {
            println!("  {act:?}");
            self.perform(act, &rows);
        }
        Ok(())
    }

    fn perform(&mut self, act: Act, rows: &[Row]) {
        let Act::Choose { depth, at, close } = act else {
            return;
        };
        if (depth, at) == (0, SHOW_DETAILS) {
            self.details = !self.details;
        }
        self.chosen = self
            .menu
            .rows(depth, rows)
            .and_then(|rows| rows.get(at))
            .map(|row| row.label.clone());
        if close {
            self.menu.close(Reason::ItemPress);
        }
    }

    fn draw(&self) {
        if !self.menu.is_open() {
            println!("  menu closed: {:?}", self.menu.reason());
            return;
        }
        let root = self.rows();
        for depth in 0..=self.menu.path().len() {
            let Some(rows) = self.menu.rows(depth, &root) else {
                return;
            };
            let lit = self.menu.highlight(depth, rows);
            for (at, row) in rows.iter().enumerate() {
                let indent = "    ".repeat(depth);
                let cursor = if lit == Some(at) { '>' } else { ' ' };
                println!("  {indent}{cursor} {}", text(row));
            }
        }
    }
}

fn text(row: &Row) -> String {
    let label = &row.label;
    match row.kind {
        Kind::Separator => "--------".to_owned(),
        Kind::Checkbox | Kind::Radio if row.checked => format!("[x] {label}"),
        Kind::Checkbox | Kind::Radio => format!("[ ] {label}"),
        Kind::Submenu(_) | Kind::Content { .. } => format!("{label} ..."),
        Kind::Item | Kind::Label if row.enabled => label.clone(),
        Kind::Item | Kind::Label => format!("({label})"),
    }
}

fn input(key: &str, depth: usize, now: Ms) -> Option<Input> {
    let list = |input| Some(Input::List(depth, input));
    match key {
        "down" => list(List::Nav(Nav::Next)),
        "up" => list(List::Nav(Nav::Previous)),
        "home" => list(List::Nav(Nav::First)),
        "end" => list(List::Nav(Nav::Last)),
        "enter" => list(List::Activate),
        "space" => list(List::Space { now }),
        "right" => Some(Input::Open),
        "left" => Some(Input::Back),
        "escape" => Some(Input::Shut(depth)),
        _ => {
            let mut typed = key.chars();
            match (typed.next(), typed.next()) {
                (Some(c), None) => list(List::Type { c, now }),
                _ => None,
            }
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let keys = if given.is_empty() {
        SCRIPT.map(str::to_owned).to_vec()
    } else {
        given
    };
    let mut host = Host::new();
    let mut now = Ms::ZERO;
    println!("open");
    host.draw();
    for key in keys {
        if !host.menu.is_open() {
            break;
        }
        now = now.after(KEY_GAP);
        println!("\n{key}");
        host.press(&key, now)?;
        host.draw();
    }
    match host.chosen {
        Some(label) => println!("\nlast choice: {label}"),
        None => println!("\nnothing chosen"),
    }
    Ok(())
}
