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
}

impl Default for Options {
    fn default() -> Self {
        Self::from_bits(0)
    }
}

impl Options {
    pub const fn from_bits(bits: u32) -> Self {
        Self {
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
pub const FILTERS: (&str, &str) = ("Filters", "Choose which files to show.");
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
