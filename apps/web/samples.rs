pub const VIEWS: [&str; 4] = ["List", "Grid", "Columns", "Gallery"];
pub const ROLES: [&str; 3] = ["Viewer", "Editor", "Admin"];
pub const FILE_TYPES: [&str; 3] = ["Documents", "Images", "Videos"];

pub const STYLES: [(&str, &str, &str, &str); 2] = [
    ("bold", "Bold", "Thicken the selection", "⌘B"),
    ("italic", "Italic", "Slant the selection", "⌘I"),
];

/// What the upload demo steps through. None is an unknown amount.
pub const UPLOADED: [Option<f64>; 4] = [Some(40.), Some(75.), Some(100.), None];
pub const ARCHIVED: &str = "You can find it in the archive.";
pub const SAVED: &str = "Everyone on the project sees them now.";
pub const SAVE_SECONDS: f64 = 1.5;

pub fn percent(value: f32) -> String {
    format!("{value}%")
}

pub fn price(value: f32) -> String {
    format!("${value}")
}

pub const GUIDE: &str = "Anyone with the link can view this file. Only editors can make changes.";
pub const DETAILS: &str = "PDF document · 2.4 MB";
pub const DISCARD: &str = "You’ll lose your unsaved edits.";

pub const SEPARATOR: (&str, &str) = ("Workspace", "Shared with your team");
pub const LINKS: [&str; 3] = ["Files", "People", "Settings"];
pub const LOADING: &str = "Loading files";
/// Primary, secondary, outline, info, success, warning and danger.
pub const BADGES: [&str; 7] = [
    "New", "Draft", "v2.4", "Syncing", "Paid", "Expiring", "Failed",
];
pub const SHORTCUTS: [(&str, &[&str]); 3] = [
    ("Search", &["⌘", "K"]),
    ("Undo", &["⌘", "Z"]),
    ("Redo", &["⌘", "⇧", "Z"]),
];
pub const PEOPLE: [&str; 6] = [
    "Ada Lovelace",
    "Alan Turing",
    "Grace Hopper",
    "Katherine Johnson",
    "Edsger Dijkstra",
    "Barbara Liskov",
];
pub const STORAGE: f64 = 372.;
pub const RECOVERY: (&str, &str) = (
    "Recovery codes",
    "Each code works once. Keep them somewhere safe, in case you lose your phone.",
);
pub const QUESTIONS: [(&str, &str, &str); 3] = [
    (
        "trial",
        "Can I try it first?",
        "Yes. Every plan starts with 14 free days.",
    ),
    (
        "seats",
        "Can I add people later?",
        "Add or remove people at any time. You pay for the days they had access.",
    ),
    (
        "export",
        "Can I export my data?",
        "Export everything as a zip file from the settings.",
    ),
];
pub const FORMATS: [(&str, &str); 3] = [
    ("bold", "Bold"),
    ("italic", "Italic"),
    ("underline", "Underline"),
];
pub const RANGES: [(&str, &str); 3] = [("day", "Day"), ("week", "Week"), ("month", "Month")];
pub const CITIES: [&str; 14] = [
    "Amsterdam",
    "Bangkok",
    "Cairo",
    "Dhaka",
    "Edinburgh",
    "Florence",
    "Geneva",
    "Helsinki",
    "Istanbul",
    "Jakarta",
    "Kyoto",
    "Lisbon",
    "Mumbai",
    "Nairobi",
];

/// What people call a score, from half a star to five.
pub fn score_words(score: Option<f32>) -> &'static str {
    match score {
        None => "Not rated yet",
        Some(score) if score <= 1. => "Poor",
        Some(score) if score <= 2. => "Fair",
        Some(score) if score <= 3. => "Good",
        Some(score) if score <= 4. => "Great",
        Some(_) => "Excellent",
    }
}
pub const AVERAGE: (f32, &str) = (3.7, "3.7 from 128 reviews");

/// The key, title and words of each step to set up a workspace.
pub const SETUP: [(&str, &str, &str); 4] = [
    ("name", "Name", "Everyone you invite sees this name."),
    ("link", "Link", "This link was free. Nothing else to do."),
    ("plan", "Plan", "Change the plan whenever you like."),
    ("team", "Team", "Invite people now, or do it later."),
];

/// Where someone is in [`SETUP`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Setup {
    at: usize,
    /// Someone else has the link, until the person continues from that step.
    pub taken: bool,
    pub ready: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            at: 2,
            taken: true,
            ready: false,
        }
    }
}

impl Setup {
    pub fn key(self) -> &'static str {
        SETUP[self.at].0
    }

    pub fn text(self) -> &'static str {
        match self.key() {
            _ if self.ready => "Your workspace is ready.",
            "link" if self.taken => "This link is taken. Next picks a free one.",
            _ => SETUP[self.at].2,
        }
    }

    pub fn is_first(self) -> bool {
        self.at == 0
    }

    pub fn next_label(self) -> &'static str {
        if self.ready {
            "Start over"
        } else if self.at + 1 == SETUP.len() {
            "Finish"
        } else {
            "Next"
        }
    }

    pub fn go(&mut self, key: &str) {
        if let Some(to) = SETUP.iter().position(|(step, ..)| *step == key) {
            self.taken &= self.key() != "link" || to < self.at;
            self.ready = false;
            self.at = to;
        }
    }

    pub fn back(&mut self) {
        self.go(SETUP[self.at.saturating_sub(1)].0);
    }

    /// Finishing with a taken link goes back to it.
    pub fn next(&mut self) {
        if self.ready {
            *self = Self {
                at: 0,
                taken: false,
                ready: false,
            };
        } else if let Some((key, ..)) = SETUP.get(self.at + 1) {
            self.go(key);
        } else if self.taken {
            self.go("link");
        } else {
            self.ready = true;
        }
    }
}

#[test]
fn a_taken_link_holds_up_the_end_until_it_is_replaced() {
    let mut setup = Setup::default();
    setup.next();
    assert_eq!((setup.key(), setup.next_label()), ("team", "Finish"));
    setup.next();
    assert_eq!((setup.key(), setup.taken), ("link", true));
    setup.back();
    assert!(setup.taken);
    for _ in 0..4 {
        setup.next();
    }
    assert!(!setup.taken && setup.ready);
    setup.next();
    assert!(setup.is_first() && !setup.ready);
}

pub const PAGES: usize = 24;
/// The page that shows first.
pub const PAGE: usize = 6;

/// The number, customer and total of each invoice on a page.
pub fn invoices(page: usize) -> [(String, &'static str, String); 4] {
    let before = u32::try_from(page.saturating_sub(1)).unwrap_or(0) * 4;
    [0, 1, 2, 3].map(|row| {
        let number = 400 - before - row;
        let (_, customer, _) = INVOICES[(number * 3 % 5) as usize];
        let total = amount(60 + number * 379 % 2400);
        (format!("INV-{number}"), customer, total)
    })
}

/// A drawing of lines through points, on a grid of 16 by 16.
pub type Drawing = &'static [&'static [[f32; 2]]];
/// The key, title, time, day and drawing of what happened to a parcel.
pub const PARCEL: [(&str, &str, &str, &str, Drawing); 3] = [
    (
        "placed",
        "Order placed",
        "09:12",
        "Monday",
        &[
            &[[2.5, 5.], [13.5, 5.], [12.5, 14.], [3.5, 14.], [2.5, 5.]],
            &[
                [5.5, 7.],
                [5.5, 4.],
                [7., 2.],
                [9., 2.],
                [10.5, 4.],
                [10.5, 7.],
            ],
        ],
    ),
    (
        "packed",
        "Packed",
        "15:40",
        "Monday",
        &[
            &[
                [8., 1.5],
                [14., 4.5],
                [14., 11.5],
                [8., 14.5],
                [2., 11.5],
                [2., 4.5],
                [8., 1.5],
            ],
            &[[2., 4.5], [8., 7.5], [14., 4.5]],
            &[[8., 7.5], [8., 14.5]],
        ],
    ),
    (
        "sent",
        "On its way",
        "07:05",
        "Tuesday",
        &[
            &[[14.5, 1.5], [9.5, 14.5], [7., 9.], [1.5, 6.5], [14.5, 1.5]],
            &[[7., 9.], [14.5, 1.5]],
        ],
    ),
];
pub const PARCEL_NOTE: (&str, &str) = ("packed", "One box, 2.1 kg");
pub const HOUSE: Drawing = &[
    &[
        [2., 14.],
        [2., 7.],
        [8., 1.5],
        [14., 7.],
        [14., 14.],
        [2., 14.],
    ],
    &[[6., 14.], [6., 9.5], [10., 9.5], [10., 14.]],
];

/// The name and `0xRRGGBB` of each accent color.
pub const ACCENTS: [(&str, u32); 5] = [
    ("Violet", 0x7c_3a_ed),
    ("Blue", 0x25_63_eb),
    ("Green", 0x15_80_3d),
    ("Amber", 0xf5_9e_0b),
    ("Red", 0xdc_26_26),
];
/// The name, hours and button of the card that takes the accent color.
pub const BAKERY: (&str, &str, &str) = ("Harbor Bakery", "Open until 18:00", "Order");
pub const COLOR_HINT: &str = "Type a color as #, rgb or oklch.";

/// A title and a line about it.
pub const PLAN: (&str, &str) = ("Garden plan", "Beds, paths and what to plant first");
pub const PLAN_HINT: &str = "Double-click a text, or press Enter on it.";

/// The title may not be empty.
pub fn check_title(title: bool, text: &str) -> Result<(), &'static str> {
    if title && text.trim().is_empty() {
        return Err("Enter a title");
    }
    Ok(())
}

pub fn storage_text(value: f64) -> String {
    format!("{value:.0} of 512 GB")
}

pub fn description(key: &str) -> &'static str {
    match key {
        "security" => "Password and sign-in",
        "alerts" => "Email notifications",
        _ => "Name and photo",
    }
}

pub fn view_icon(view: &str) -> &'static [[f32; 4]] {
    match view {
        "Grid" => &[
            [1., 1., 6., 6.],
            [9., 1., 6., 6.],
            [1., 9., 6., 6.],
            [9., 9., 6., 6.],
        ],
        "Columns" => &[[1., 2., 4., 12.], [6., 2., 4., 12.], [11., 2., 4., 12.]],
        "Gallery" => &[
            [1., 1., 14., 9.],
            [1., 12., 4., 3.],
            [6., 12., 4., 3.],
            [11., 12., 4., 3.],
        ],
        _ => &[[1., 2., 14., 2.], [1., 7., 14., 2.], [1., 12., 14., 2.]],
    }
}

use crate::{ButtonKind, ButtonSize, TabVariant};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IconPosition {
    Start,
    None,
    End,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Options {
    pub kind: ButtonKind,
    pub size: ButtonSize,
    pub icon: IconPosition,
    pub loading: bool,
    pub tabs: TabVariant,
    pub vertical: bool,
    /// What the reader picked of the choices that only this component has.
    picks: [u8; 3],
}

impl Default for Options {
    fn default() -> Self {
        Self::from_bits(0)
    }
}

impl Options {
    /// The place of the pick in the choice at `at`. The first one is the default.
    pub fn pick(self, at: usize) -> u8 {
        self.picks.get(at).copied().unwrap_or_default()
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self {
            picks: [pick(bits, 16), pick(bits, 18), pick(bits, 20)],
            kind: match bits & 7 {
                1 => ButtonKind::Outline,
                2 => ButtonKind::Secondary,
                3 => ButtonKind::Ghost,
                4 => ButtonKind::Danger,
                5 => ButtonKind::Link,
                _ => ButtonKind::Primary,
            },
            size: match (bits >> 3) & 3 {
                1 => ButtonSize::Xs,
                2 => ButtonSize::Sm,
                3 => ButtonSize::Lg,
                _ => ButtonSize::Default,
            },
            icon: match (bits >> 5) & 3 {
                1 => IconPosition::Start,
                2 => IconPosition::End,
                _ => IconPosition::None,
            },
            loading: bits & (1 << 7) != 0,
            vertical: bits & (1 << 10) != 0,
            tabs: if bits & (1 << 8) == 0 {
                TabVariant::Pill
            } else {
                TabVariant::Line
            },
        }
    }
}

const fn pick(bits: u32, at: u32) -> u8 {
    (bits >> at & 3).to_le_bytes()[0]
}

#[cfg(any(test, target_arch = "wasm32"))]
pub fn preview_theme(dark: bool, compact: bool, bits: u32) -> crate::Theme {
    use crate::theme::{Density, RADIUS, Radii};

    let mut style = crate::theme(dark).with_density(Density::new(compact));
    if bits & (1 << 9) != 0 {
        style = style.with_motion_scale(0.);
    }
    if let Ok(radius @ 1..=13) = u8::try_from((bits >> 11) & 15) {
        let value = f32::from(radius - 1);
        style = style.with_radii(Radii {
            md: value,
            lg: value,
            ..RADIUS
        });
    }
    style
}

#[test]
fn preview_radius_overrides_both_densities_without_changing_default_metrics() {
    for compact in [false, true] {
        let default = preview_theme(false, compact, 0).control();
        let square = preview_theme(false, compact, 1 << 11).control();
        let rounded = preview_theme(true, compact, (13 << 11) | (1 << 9));
        assert!((default.height - square.height).abs() < f32::EPSILON);
        assert!(square.radius.abs() < f32::EPSILON);
        assert!(default.radius > square.radius);
        assert!((rounded.control().radius - 12.).abs() < f32::EPSILON);
        assert!(rounded.motion_scale().abs() < f32::EPSILON);
    }
}

pub const PASSWORD: &str = "tulip-harbor-42";
pub const GUESTS: (f64, f64, f64) = (2., 1., 12.);
pub const BUDGET: (f64, f64) = (1250., 50.);
pub const CODE_LENGTH: usize = 6;

use crate::calendar::{Date, DateRange, Rules, Value};

/// A fixed day, so that the previews look the same on every day.
pub fn today() -> Date {
    day(10, 16)
}

pub fn day(month: u8, day: u8) -> Date {
    Date::new(2026, month, day).unwrap_or(Date::MIN)
}

pub fn range(from: Date, to: Date) -> Value {
    Value::Range(Some(DateRange::new(from, to)))
}

pub const DAY_MODES: [(&str, &str); 3] = [
    ("one", "One day"),
    ("several", "Several"),
    ("range", "Range"),
];

pub fn is_booked(date: Date) -> bool {
    [(10, 22), (10, 23), (11, 11), (11, 12), (11, 13)].contains(&(date.month(), date.day()))
}

/// The picked days in another mode, or nothing if the rules do not allow them.
pub fn recast(value: &Value, mode: &str, rules: &Rules<'_>) -> Value {
    let cast = |dates: Vec<Date>| match mode {
        "one" => Value::Single(dates.first().copied()),
        "several" => Value::Multiple(dates),
        _ => {
            let ends = dates.first().zip(dates.last());
            Value::Range(ends.map(|(from, to)| DateRange::new(*from, *to)))
        }
    };
    let next = cast(value.dates());
    if rules.allow(&next) {
        next
    } else {
        cast(Vec::new())
    }
}

/// The hour that the wheel skips, counted from 1 o'clock.
pub const NOON: usize = 11;

/// The labels of the wheels for hours, minutes, and morning or afternoon.
pub fn pickup_times() -> [Vec<String>; 3] {
    let two = |n: usize| format!("{n:02}");
    [
        (1..=12).map(|hour| hour.to_string()).collect(),
        (0..60).step_by(5).map(two).collect(),
        vec!["AM".into(), "PM".into()],
    ]
}

/// Where the wheels start: 10:30 AM.
pub const PICKUP: [usize; 3] = [9, 6, 0];

pub fn pickup_text(wheels: [Option<usize>; 3]) -> String {
    let labels = pickup_times();
    let label = |at: usize| wheels[at].and_then(|index| labels[at].get(index));
    match (label(0), label(1), label(2)) {
        (Some(hour), Some(minute), Some(half)) => format!("Pickup at {hour}:{minute} {half}"),
        _ => String::new(),
    }
}
pub const LANGUAGES: [(&str, &str, bool); 7] = [
    ("bn", "Bengali", true),
    ("en", "English", true),
    ("fr", "French", true),
    ("de", "German", true),
    ("ja", "Japanese", true),
    ("la", "Latin", false),
    ("es", "Spanish", true),
];
pub const TAGS: [(&str, &str); 6] = [
    ("bug", "Bug"),
    ("design", "Design"),
    ("docs", "Docs"),
    ("infra", "Infrastructure"),
    ("research", "Research"),
    ("security", "Security"),
];
/// The tags that load as someone types.
const MORE_TAGS: [(&str, &str); 22] = [
    ("accounts", "Accounts"),
    ("api", "API"),
    ("billing", "Billing"),
    ("bug", "Bug"),
    ("colors", "Colors"),
    ("design", "Design"),
    ("docs", "Docs"),
    ("errors", "Errors"),
    ("icons", "Icons"),
    ("imports", "Imports"),
    ("infra", "Infrastructure"),
    ("invoices", "Invoices"),
    ("keyboard", "Keyboard"),
    ("mobile", "Mobile"),
    ("onboarding", "Onboarding"),
    ("performance", "Performance"),
    ("printing", "Printing"),
    ("research", "Research"),
    ("search", "Search"),
    ("security", "Security"),
    ("sharing", "Sharing"),
    ("translations", "Translations"),
];
const TAGS_A_PAGE: usize = 8;
pub const TAG_SECONDS: f64 = 0.8;
pub const TAG_HINT: &str = "Search for “errors” to see one fail.";

/// A key and a name for each tag on a page, and whether there are more.
pub type Tags = (Vec<(String, String)>, bool);

/// What a server would answer. `fails` has the search that goes wrong the first time.
pub fn find_tags(query: &str, page: usize, fails: &AtomicBool) -> Result<Tags, ()> {
    let query = query.trim().to_lowercase();
    if query.starts_with("err") && fails.fetch_xor(true, Relaxed) {
        return Err(());
    }
    let found = MORE_TAGS.iter().filter(|(_, name)| {
        let name = name.to_lowercase();
        name.split(' ').any(|word| word.starts_with(&query))
    });
    let rest: Vec<_> = found.skip(page * TAGS_A_PAGE).collect();
    let tags = rest.iter().take(TAGS_A_PAGE);
    let tags = tags.map(|(key, name)| ((*key).to_owned(), (*name).to_owned()));
    Ok((tags.collect(), rest.len() > TAGS_A_PAGE))
}

#[test]
fn a_page_of_tags_says_whether_more_follow_and_one_search_fails_once() {
    let fails = AtomicBool::new(true);
    let count = |query, page| find_tags(query, page, &fails).map(|(tags, more)| (tags.len(), more));
    assert_eq!(count("", 0), Ok((8, true)));
    assert_eq!(count("", 2), Ok((6, false)));
    assert_eq!(count("zebra", 0), Ok((0, false)));
    assert_eq!(count("errors", 0), Err(()));
    assert_eq!(count("errors", 0), Ok((1, false)));
}

/// The key, name and work of people to mention.
pub const CREW: [(&str, &str, &str); 6] = [
    ("ada", "Ada Lovelace", "Product"),
    ("alan", "Alan Turing", "Research"),
    ("grace", "Grace Hopper", "Engineering"),
    ("katherine", "Katherine Johnson", "Data"),
    ("edsger", "Edsger Dijkstra", "Engineering"),
    ("barbara", "Barbara Liskov", "Design"),
];
/// The key, name and other words of each command, and what it says once it ran.
pub const ACTIONS: [(&str, &str, &str, &str); 4] = [
    ("close", "Close this issue", "done resolve", "Issue closed"),
    ("assign", "Assign to me", "take own", "Assigned to you"),
    ("copy", "Copy the link", "share url", "Link copied"),
    ("mute", "Mute this issue", "silence", "Issue muted"),
];
/// The text and tokens that the token input starts with.
pub const FILTER: &str = "[@Grace Hopper](person:grace) [@Design](tag:design) ";

pub const GREETING: &str = "Hello! Where would you like to go?";
pub const ANSWER: &str = "The coast is calm this time of year. Take the early train, leave your \
    bags at the harbor and walk up to the lighthouse before lunch. The path back through the \
    dunes takes about an hour.";
/// How long the app thinks before it answers, and then how long each word takes.
pub const THINKING: f64 = 0.8;
pub const WORD: f64 = 0.12;

/// The start of the answer. None once every word is there.
pub fn answer(words: usize) -> Option<String> {
    let mut all = ANSWER.split_whitespace();
    let start: Vec<_> = all.by_ref().take(words).collect();
    all.next().map(|_| start.join(" "))
}

pub const ATTACHMENT_TYPES: &str = "image/*,application/pdf";
pub const PHOTO_TYPES: &str = "image/png,image/jpeg";
pub const PHOTO_SIZE: u64 = 5_000_000;
pub const PHOTO_RULES: &str = "PNG or JPEG, up to 5 MB each. This page uploads nothing.";
/// The width and height of the photo to crop.
pub const PHOTO: [u16; 2] = [480, 320];

pub fn length(pixels: u32) -> f32 {
    f32::from(u16::try_from(pixels).unwrap_or(u16::MAX))
}

/// The place and the size of a crop.
pub fn crop_text([x, y, width, height]: [u32; 4]) -> [String; 2] {
    [format!("x {x}, y {y}"), format!("{width} × {height} px")]
}
pub const UPLOAD_FAILED: &str = "Upload failed";

/// A group, then each command's key, name, keywords and shortcut.
pub type Commands = (
    &'static str,
    &'static [(
        &'static str,
        &'static str,
        &'static str,
        &'static [&'static str],
    )],
);
pub const COMMANDS: [Commands; 2] = [
    (
        "Files",
        &[
            ("new", "New file", "create", &["⌘", "N"]),
            ("find", "Find in files", "search", &["⌘", "⇧", "F"]),
            ("share", "Share", "invite link", &[]),
        ],
    ),
    (
        "View",
        &[
            ("theme", "Change theme", "dark light", &[]),
            ("sidebar", "Toggle sidebar", "panel", &["⌘", "B"]),
            ("settings", "Settings", "preferences", &["⌘", ","]),
        ],
    ),
];

/// Name, role and location of the person on the hover card.
pub const PROFILE: (&str, &str, &str) = ("Grace Hopper", "Compiler engineer", "New York");
pub const FILTERS: (&str, &str) = ("Filters", "Choose which places to show.");
pub const NEARBY: (&str, &str) = ("Places nearby", "Press a name on the map.");
pub const PLACE_KINDS: [&str; 3] = ["Cafés", "Parks", "Museums"];

/// A place on the map: how far across it is, and how far down in pixels.
pub struct Place {
    pub name: &'static str,
    pub kind: &'static str,
    pub away: &'static str,
    pub at: (f32, f32),
}

const fn place(name: &'static str, kind: usize, away: &'static str, at: (f32, f32)) -> Place {
    let kind = PLACE_KINDS[kind];
    Place {
        name,
        kind,
        away,
        at,
    }
}

/// The height of the drawer that leaves the map usable.
pub const PEEK: f32 = 88.;
/// Sorted by distance.
pub const PLACES: [Place; 5] = [
    place("Harbor Café", 0, "200 m", (0.55, 168.)),
    place("Mill Garden", 1, "450 m", (0.1, 128.)),
    place("Tide Museum", 2, "600 m", (0.5, 84.)),
    place("North Café", 0, "1.1 km", (0.14, 212.)),
    place("Elm Park", 1, "1.4 km", (0.6, 252.)),
];
/// The parts of the map: left, top, width and height, as shares of it.
pub const PARK: [f32; 4] = [0.02, 0.315, 0.4, 0.185];
pub const LAKE: [f32; 4] = [0.82, 0.315, 0.18, 0.405];
pub const STREETS: [[f32; 4]; 5] = [
    [0., 0.28, 1., 0.035],
    [0., 0.72, 1., 0.02],
    [0.42, 0., 0.03, 1.],
    [0.8, 0.28, 0.02, 0.72],
    [0., 0.5, 0.42, 0.015],
];
pub const CLIP_ACTIONS: [&str; 4] = ["Cut", "Copy", "Paste", "Delete"];
pub const PANES: [(&str, &str); 2] = [
    (
        "Files",
        "Drag the divider, or focus it and use the arrow keys.",
    ),
    ("Preview", "Press Enter on the divider to hide the files."),
];
pub const PATHS: [&str; 7] = [
    "assets/logo.svg",
    "assets/icons/check.svg",
    "assets/icons/close.svg",
    "src/main.rs",
    "src/theme.rs",
    "archive/",
    "README.md",
];
pub const COLUMNS: [&str; 3] = ["Invoice", "Customer", "Total"];
pub const INVOICES: [(&str, &str, u32); 5] = [
    ("INV-104", "Juniper Studio", 1240),
    ("INV-103", "Northwind", 380),
    ("INV-102", "Harbor Bakery", 95),
    ("INV-101", "Atlas Maps", 2150),
    ("INV-100", "Field Notes", 640),
];

pub fn amount(value: u32) -> String {
    let thousands = value / 1000;
    if thousands == 0 {
        format!("${value}")
    } else {
        format!("${thousands},{:03}", value % 1000)
    }
}
