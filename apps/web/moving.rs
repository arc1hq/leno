//! What the previews of things that people move hold, for both renderers.
use crate::ui::{
    canvas::{Change as Edit, End, Fit, Item, Limits, Options, Padding, Port, Side},
    sortable::{Item as Task, sort_to},
    swipe_actions::{Action, Item as Swipe, Tone as Color},
    week_view::{Change, Day, Event, Moment, Slot, Tone},
};

/// The days of the week view. Fixed, so that its pictures never change.
const MONDAY: i32 = 12;
const DAYS: [(&str, &str); 5] = [
    ("Mon 12", "Monday 12 October"),
    ("Tue 13", "Tuesday 13 October"),
    ("Wed 14", "Wednesday 14 October"),
    ("Thu 15", "Thursday 15 October"),
    ("Fri 16", "Friday 16 October"),
];
pub const NOW: Moment = at(2, 10, 20);
const LUNCH: [u16; 2] = [12 * 60, 13 * 60];
pub const BUSY: (&str, &str) = ("That overlaps lunch", "Keep 12:00 to 13:00 free.");

const fn at(day: i32, hour: u16, minute: u16) -> Moment {
    Moment::new(MONDAY + day, hour * 60 + minute)
}

pub fn days() -> impl Iterator<Item = Day> {
    (MONDAY..)
        .zip(DAYS)
        .map(|(number, (label, name))| Day::new(number, label).name(name))
}

pub struct Plan {
    meetings: Vec<(String, &'static str, Slot, Tone)>,
    added: usize,
}

impl Default for Plan {
    fn default() -> Self {
        let whole = |first, last| Slot::days(MONDAY + first, MONDAY + last);
        let meetings = [
            (
                "planning",
                "Planning",
                Slot::new(at(0, 9, 30), at(0, 10, 30)),
                Tone::Info,
            ),
            (
                "review",
                "Design review",
                Slot::new(at(1, 9, 30), at(1, 11, 0)),
                Tone::Info,
            ),
            (
                "budget",
                "Budget",
                Slot::new(at(1, 10, 15), at(1, 11, 45)),
                Tone::Success,
            ),
            (
                "all-hands",
                "All hands",
                Slot::new(at(2, 11, 0), at(2, 12, 0)),
                Tone::Neutral,
            ),
            (
                "release",
                "Release",
                Slot::new(at(2, 22, 0), at(3, 1, 30)),
                Tone::Warning,
            ),
            (
                "interview",
                "Interview",
                Slot::new(at(3, 10, 0), at(3, 11, 0)),
                Tone::Info,
            ),
            ("report", "Report due", whole(1, 1), Tone::Danger),
            ("offsite", "Team offsite", whole(3, 4), Tone::Success),
        ];
        Self {
            meetings: meetings
                .map(|(key, title, slot, tone)| (key.into(), title, slot, tone))
                .into(),
            added: 0,
        }
    }
}

impl Plan {
    pub fn events(&self) -> impl Iterator<Item = Event> {
        self.meetings.iter().map(|(key, title, slot, tone)| {
            Event::new(key.clone(), *title, *slot)
                .tone(*tone)
                .locked(key == "all-hands")
        })
    }

    /// Returns false for a meeting during lunch.
    pub fn change(&mut self, change: &Change) -> bool {
        match change {
            Change::Add(slot) | Change::Move(_, slot) if over_lunch(slot) => return false,
            Change::Add(slot) => {
                self.added += 1;
                let key = format!("new-{}", self.added);
                self.meetings.push((key, "New event", *slot, Tone::Info));
            }
            Change::Move(key, slot) => {
                for meeting in self.meetings.iter_mut().filter(|meeting| meeting.0 == *key) {
                    meeting.2 = *slot;
                }
            }
            Change::Remove(key) => self.meetings.retain(|meeting| meeting.0 != *key),
        }
        true
    }

    #[cfg(test)]
    pub fn slot(&self, key: &str) -> Option<Slot> {
        let found = self.meetings.iter().find(|meeting| meeting.0 == key);
        found.map(|meeting| meeting.2)
    }
}

fn over_lunch(slot: &Slot) -> bool {
    let [from, to] = LUNCH;
    !slot.all_day
        && (slot.start.day..=slot.end.day)
            .any(|day| slot.start < Moment::new(day, to) && slot.end > Moment::new(day, from))
}

/// The width of a column that lets three of them fit the preview.
pub const COLUMN: f32 = 176.;
/// The most cards that the second column holds.
const LIMIT: usize = 2;

pub struct Card {
    pub key: &'static str,
    pub title: &'static str,
    votes: u32,
    voted: bool,
}

impl Card {
    pub fn votes(&self) -> String {
        let count = self.votes + u32::from(self.voted);
        format!("{count} {}", if count == 1 { "vote" } else { "votes" })
    }
}

pub struct Cards {
    pub columns: Vec<(&'static str, &'static str, Vec<&'static str>)>,
    cards: [Card; 6],
}

impl Default for Cards {
    fn default() -> Self {
        let card = |key, title, votes| Card {
            key,
            title,
            votes,
            voted: false,
        };
        Self {
            columns: vec![
                ("next", "Next", vec!["dark", "export", "search"]),
                ("doing", "Doing (max. 2)", vec!["sync"]),
                ("done", "Done", vec!["import", "invites"]),
            ],
            cards: [
                card("dark", "Dark icons", 8),
                card("export", "CSV export", 5),
                card("search", "Search", 2),
                card("sync", "Offline sync", 12),
                card("import", "Import", 4),
                card("invites", "Invites", 1),
            ],
        }
    }
}

impl Cards {
    pub fn cards(&self, keys: &[&'static str]) -> Vec<&Card> {
        let find = |key| self.cards.iter().find(|card| card.key == key);
        keys.iter().copied().filter_map(find).collect()
    }

    pub fn card(&self, key: &str) -> Option<&Card> {
        self.cards.iter().find(|card| card.key == key)
    }

    pub fn is_full(&self) -> bool {
        let doing = self.columns.iter().find(|(key, ..)| *key == "doing");
        doing.is_some_and(|(.., cards)| cards.len() >= LIMIT)
    }

    /// Returns false for more cards than the second column holds, such as two
    /// that were moved together.
    pub fn arrange<K: AsRef<str>>(&mut self, order: &[(K, Vec<K>)]) -> bool {
        let mut full = order.iter().filter(|(key, _)| key.as_ref() == "doing");
        if full.any(|(_, cards)| cards.len() > LIMIT) {
            return false;
        }
        for (column, _, keys) in &mut self.columns {
            let cards = order.iter().find(|(key, _)| key.as_ref() == *column);
            let cards = cards.iter().flat_map(|(_, cards)| cards);
            *keys = cards
                .filter_map(|key| self.cards.iter().find(|card| card.key == key.as_ref()))
                .map(|card| card.key)
                .collect();
        }
        true
    }

    pub fn vote(&mut self, key: &str) {
        for card in self.cards.iter_mut().filter(|card| card.key == key) {
            card.voted = !card.voted;
        }
    }
}

pub const LAYOUTS: [(&str, &str); 2] = [("list", "List"), ("grid", "Grid")];

pub struct Tasks {
    pub layout: &'static str,
    pub items: Vec<Task>,
}

impl Default for Tasks {
    fn default() -> Self {
        let task = |key: &str, name: &str| Task::new(key, name);
        Self {
            layout: "list",
            items: vec![
                task("outline", "Outline"),
                task("draft", "First draft"),
                task("photos", "Photos"),
                task("publish", "Publish").disabled(true),
            ],
        }
    }
}

impl Tasks {
    pub fn is_grid(&self) -> bool {
        self.layout == "grid"
    }

    pub fn choose(&mut self, layout: &str) {
        let chosen = LAYOUTS.into_iter().find(|(key, _)| *key == layout);
        self.layout = chosen.map_or(self.layout, |(key, _)| key);
    }

    pub fn sort(&mut self, order: &[String]) {
        sort_to(&mut self.items, order, |task| &task.key);
    }
}

#[derive(Clone)]
pub struct Message {
    pub key: &'static str,
    pub from: &'static str,
    pub about: &'static str,
    pub unread: bool,
}

pub const NO_MESSAGES: &str = "No messages left";

#[derive(Clone)]
pub struct Mail {
    pub messages: Vec<Message>,
    /// What left the list, with the toast that can bring it back.
    gone: Vec<(String, usize, Message)>,
}

impl Default for Mail {
    fn default() -> Self {
        let message = |key, from, about, unread| Message {
            key,
            from,
            about,
            unread,
        };
        Self {
            messages: vec![
                message("lunch", "Ada", "Lunch on Friday?", true),
                message("invoice", "Juniper Studio", "Invoice for September", true),
                message("photos", "Grace", "Photos from the trip", false),
                message("keys", "Alan", "I have your keys", false),
            ],
            gone: Vec::new(),
        }
    }
}

impl Mail {
    pub fn rows(&self, disabled: bool) -> Vec<Swipe> {
        let row = |message: &Message| {
            let read = if message.unread { "Read" } else { "Unread" };
            let name = format!("{}, {}", message.from, message.about);
            Swipe::new(message.key, name)
                .start([Action::new("read", read).tone(Color::Accent)])
                .end([
                    Action::new("archive", "Archive").tone(Color::Success),
                    Action::new("delete", "Delete").tone(Color::Danger),
                ])
                .disabled(disabled)
        };
        self.messages.iter().map(row).collect()
    }

    pub fn message(&self, key: &str) -> Option<&Message> {
        self.messages.iter().find(|message| message.key == key)
    }

    /// Runs an action. `tell` shows what left the list and returns the toast.
    pub fn act(&mut self, key: &str, action: &str, tell: impl FnOnce(&'static str) -> String) {
        let Some(at) = self.messages.iter().position(|message| message.key == key) else {
            return;
        };
        if action == "read" {
            for message in self
                .messages
                .iter_mut()
                .filter(|message| message.key == key)
            {
                message.unread = !message.unread;
            }
            return;
        }
        let message = self.messages.remove(at);
        let toast = tell(if action == "archive" {
            "Message archived"
        } else {
            "Message deleted"
        });
        self.gone.push((toast, at, message));
    }

    pub fn undo(&mut self, toast: &str) {
        let Some(at) = self.gone.iter().position(|(id, ..)| id == toast) else {
            return;
        };
        let (_, at, message) = self.gone.remove(at);
        self.messages.insert(at.min(self.messages.len()), message);
    }
}

pub const CAPTION: &str = "Autumn sale";

pub struct Diagram {
    pub items: Vec<Item>,
    pub links: Vec<(End, End)>,
}

impl Default for Diagram {
    fn default() -> Self {
        let out = |name: &str| Port::new("out", name, Side::Right);
        let into = |key: &str, name: &str| Port::new(key, name, Side::Left);
        let limits = Limits {
            min: [120., 88.],
            max: [320., 240.],
            ..Limits::default()
        };
        Self {
            items: vec![
                Item::new("photo", "Photo", [0., 0., 144., 64.]).port(out("image")),
                Item::new("blur", "Blur", [208., 0., 144., 64.])
                    .port(into("in", "source"))
                    .port(out("image")),
                Item::new("caption", "Caption", [104., 104., 248., 80.]).port(out("text")),
                Item::new("poster", "Poster", [432., 24., 160., 144.])
                    .resizable(limits)
                    .port(into("image", "image").at(0.3))
                    .port(into("text", "text").at(0.7)),
            ],
            links: vec![
                (End::new("photo", "out"), End::new("blur", "in")),
                (End::new("blur", "out"), End::new("poster", "image")),
            ],
        }
    }
}

/// Links run from an output to an input of another item.
pub fn joins(from: &End, to: &End) -> bool {
    from.item != to.item && from.port == "out" && to.port != "out"
}

/// Keeps everything clear of the zoom buttons.
pub fn options(read_only: bool) -> Options {
    Options {
        fit: Fit {
            padding: Padding {
                top: 24.,
                right: 24.,
                bottom: 64.,
                left: 24.,
            },
            ..Fit::default()
        },
        read_only,
        ..Options::default()
    }
}

impl Diagram {
    pub fn apply(&mut self, change: &Edit) {
        match change {
            Edit::Select(_) | Edit::View(_) => {}
            Edit::Move(moves) => {
                for (key, [x, y]) in moves {
                    for item in self.items.iter_mut().filter(|item| item.key == *key) {
                        [item.rect[0], item.rect[1]] = [*x, *y];
                    }
                }
            }
            Edit::Resize(key, rect) => {
                for item in self.items.iter_mut().filter(|item| item.key == *key) {
                    item.rect = *rect;
                }
            }
            Edit::Link(from, to) => {
                let link = (from.clone(), to.clone());
                let linked = self.links.contains(&link);
                // An input has one link, and making the same one again removes it.
                self.links.retain(|(_, end)| end != to);
                if !linked {
                    self.links.push(link);
                }
            }
            Edit::Delete(keys) => {
                self.items.retain(|item| !keys.contains(&item.key));
                let gone = |end: &End| keys.contains(&end.item);
                self.links.retain(|(from, to)| !gone(from) && !gone(to));
            }
        }
    }

    /// What the card of an item says below its name. The poster shows the
    /// caption once it has everything.
    pub fn note<'a>(&self, item: &str, caption: &'a str) -> &'a str {
        let fed = |port| {
            self.links
                .iter()
                .any(|(_, to)| to.item == item && to.port == port)
        };
        match item {
            "photo" => "beach.jpg",
            "blur" if fed("in") => "8 px",
            "blur" => "Needs an image",
            _ => match (fed("image"), fed("text")) {
                (true, true) => caption,
                (true, false) => "Needs a caption",
                (false, true) => "Needs an image",
                (false, false) => "Link an image and a caption",
            },
        }
    }
}
