use crate::{
    Choice, Control, PANEL, PROGRESS, Panels, Progress, SLIDER, SPACE, Slider, Spring, TOAST,
    TOOLTIP, TYPE, Text, Toast, Tooltip,
};

/// Dimensions of a control before its corners, which come from the theme's radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub height: f32,
    pub padding: f32,
    pub gap: f32,
    pub icon: f32,
    pub font: Text,
}

impl Size {
    pub const fn control(self, radius: f32) -> Control {
        Control {
            height: self.height,
            padding: self.padding,
            radius: radius.max(0.0),
            gap: self.gap,
            icon: self.icon,
            font: self.font,
        }
    }
}

/// One character of a code. `gap` separates neighbours, and `break_gap` surrounds
/// the dash between two groups.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub size: f32,
    pub gap: f32,
    pub break_gap: f32,
    pub font: Text,
}

/// The stars of a rating. Each one sits in the middle of its own part of the
/// row, with half the `gap` on each side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stars {
    pub size: f32,
    pub gap: f32,
}

/// The drop area holds its text `padding` from the edge. Each file's row holds
/// a square of `media` beside its text, `inset` from the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FileInput {
    pub padding: f32,
    pub icon: f32,
    pub media: f32,
    pub inset: f32,
    pub gap: f32,
}

/// Dimensions that change with the view's density. `field` is the type inside
/// text editors and select triggers. A dialog action wraps below `action_width`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub control: Size,
    pub field: Text,
    pub choice: Choice,
    pub action_width: f32,
    pub tab_rail: f32,
    pub menu_width: f32,
    pub menu_row: f32,
    pub select_width: f32,
    pub select_row: f32,
    pub slot: Slot,
    pub stars: Stars,
    pub file_input: FileInput,
}

/// Button sizes that ignore the view's density.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buttons {
    pub xs: Size,
    pub sm: Size,
    pub lg: Size,
}

/// `icon_padding` replaces `padding` on a side that holds an icon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Badge {
    pub height: f32,
    pub padding: f32,
    pub icon_padding: f32,
    pub gap: f32,
    pub icon: f32,
    pub font: Text,
}

/// A keycap is at least as wide as it is tall. `gap` separates the caps of one shortcut.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kbd {
    pub height: f32,
    pub padding: f32,
    pub gap: f32,
    pub font: Text,
}

/// `sweep` and `pulse` are the seconds one cycle takes, with and without travel.
/// `band` is the sheen's width, and `dim` the pulse's lowest opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skeleton {
    pub line: f32,
    pub gap: f32,
    pub band: f32,
    pub sweep: f32,
    pub pulse: f32,
    pub dim: f32,
}

/// `badge` is the diameter of the status dot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Avatar {
    pub size: f32,
    pub badge: f32,
    pub font: Text,
}

/// Grouped avatars cover `overlap` of the one before, behind a ring `cutout` wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Avatars {
    pub sm: Avatar,
    pub md: Avatar,
    pub lg: Avatar,
    pub overlap: f32,
    pub cutout: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    pub track: f32,
    pub gap: f32,
    pub fill: Spring,
    pub label: Text,
    pub value: Text,
}

/// Rows that show and hide a panel. `padding` is above and below a row's text
/// and below the panel's content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disclosure {
    pub padding: f32,
    pub gap: f32,
    pub icon: f32,
    pub turn: Spring,
    pub slide: Spring,
    pub title: Text,
    pub content: Text,
}

/// `bar` is the width that takes the pointer and `thumb` the width that is drawn.
/// A thumb is never shorter than `least`. `fade` is the length of an edge's fade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollArea {
    pub bar: f32,
    pub thumb: f32,
    pub inset: f32,
    pub least: f32,
    pub fade: f32,
}

/// A list of options. `height` is the most it grows before it scrolls. `heading`
/// labels a group, and `empty` replaces the options when none match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct List {
    pub padding: f32,
    pub height: f32,
    pub heading: Text,
    pub empty: Text,
}

/// A chosen value inside a field. `remove` is the width of its remove button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chip {
    pub height: f32,
    pub padding: f32,
    pub gap: f32,
    pub remove: f32,
    /// The least width of the text beside chips, before it wraps below them.
    pub text: f32,
    pub font: Text,
}

/// A palette holds its field and list `inset` from the edge and from each other.
/// `top` is its distance from the top of the window, as a share of the height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    pub width: f32,
    pub inset: f32,
    pub field: f32,
    pub row: f32,
    pub height: f32,
    pub empty: f32,
    pub top: f32,
}

/// Content shown beside a link or avatar while the pointer rests on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverCard {
    pub width: f32,
    pub padding: f32,
    pub gap: f32,
}

/// A panel that slides in from an edge. `width` applies to the sides, and
/// `share` is the most of the window it covers. `room` stays clear above a
/// drawer at the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawer {
    pub width: f32,
    pub share: f32,
    pub room: f32,
    pub padding: f32,
    pub handle: [f32; 2],
    pub enter: Spring,
    pub exit: Spring,
}

/// A bar of buttons or menus. Items sit `inset` from its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub inset: f32,
    pub gap: f32,
    pub padding: f32,
}

/// The line between resizable panes. `hit` is the width that takes the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    pub line: f32,
    pub hit: f32,
    pub grip: [f32; 2],
}

/// Each level moves in by `indent`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub row: f32,
    pub padding: f32,
    pub gap: f32,
    pub indent: f32,
    pub icon: f32,
    pub font: Text,
}

/// Rows sit on a panel `inset` from the edge, below the header.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Table {
    pub inset: f32,
    pub header: f32,
    pub row: f32,
    pub padding: f32,
    pub heading: Text,
    pub cell: Text,
}

/// Steps joined by lines. `mark` is the diameter of a step's number, and `inset`
/// the space around the button that holds it. A horizontal line is at least
/// `least` long, and `space` separates vertical steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stepper {
    pub mark: f32,
    pub icon: f32,
    pub inset: f32,
    pub gap: f32,
    pub line: f32,
    pub least: f32,
    pub space: f32,
    pub number: Text,
    pub title: Text,
    pub description: Text,
}

/// Events joined by a line. An event has a `dot`, or an icon in a `disc`. `rest`
/// keeps the line off the markers, and `space` separates events.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    pub dot: f32,
    pub disc: f32,
    pub icon: f32,
    pub line: f32,
    pub rest: f32,
    pub gap: f32,
    pub space: f32,
    pub title: Text,
    pub time: Text,
    pub content: Text,
    pub heading: Text,
}

/// Days on a panel `inset` from the edge, below their headings. `hour` is the
/// height of an hour and `day` the least width of a day. `gutter` holds the
/// times. No event is lower than `event`, which is also the height of one that
/// takes whole days. `gap` separates events, and `now` is the dot of the current
/// time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Week {
    pub inset: f32,
    pub header: f32,
    pub gutter: f32,
    pub hour: f32,
    pub day: f32,
    pub event: f32,
    pub padding: f32,
    pub gap: f32,
    pub now: f32,
    pub heading: Text,
    pub title: Text,
    pub time: Text,
}

/// Columns of cards, `gap` apart. Cards sit `inset` from the edge of a column and
/// from each other, below its heading. `padding` is inside a card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub width: f32,
    pub gap: f32,
    pub inset: f32,
    pub header: f32,
    pub padding: f32,
    pub heading: Text,
    pub card: Text,
}

/// The square of a color picker is `height` tall, and `thumb` marks the color on
/// it. `swatch` is the side of a preset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorPicker {
    pub height: f32,
    pub thumb: f32,
    pub swatch: f32,
}

/// A surface with items. Background dots are at most `step` apart. `dot`, `port`
/// and `handle` are widths, and `link` is the thickness of a link. The zoom
/// controls stay `inset` from the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pub step: f32,
    pub dot: f32,
    pub port: f32,
    pub handle: f32,
    pub link: f32,
    pub inset: f32,
}

/// `gap` separates two slides. A page takes `settle` seconds to come to rest.
/// `hit` is the side that takes the pointer around each `dot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carousel {
    pub gap: f32,
    pub settle: f32,
    pub dot: f32,
    pub hit: f32,
}

/// A box for messages. Its parts sit `inset` from the edge and `gap` from each other.
/// `file` is the width of an attached file. The text grows to `rows` lines before it
/// scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Composer {
    pub inset: f32,
    pub gap: f32,
    pub file: f32,
    pub rows: u16,
}

/// The size of every component. Change a field to resize that component
/// throughout the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub regular: Sizes,
    pub compact: Sizes,
    pub button: Buttons,
    pub panel: Panels,
    pub tooltip: Tooltip,
    pub slider: Slider,
    pub progress: Progress,
    pub toast: Toast,
    pub badge: Badge,
    pub kbd: Kbd,
    pub spinner: f32,
    pub skeleton: Skeleton,
    pub avatar: Avatars,
    pub meter: Meter,
    pub disclosure: Disclosure,
    pub scroll_area: ScrollArea,
    pub separator: f32,
    pub list: List,
    pub chip: Chip,
    pub command: Command,
    pub hover_card: HoverCard,
    pub drawer: Drawer,
    pub menubar: Bar,
    pub toolbar: Bar,
    pub divider: Divider,
    pub tree: Tree,
    pub table: Table,
    pub stepper: Stepper,
    pub timeline: Timeline,
    pub week: Week,
    pub board: Board,
    pub color_picker: ColorPicker,
    pub canvas: Canvas,
    pub carousel: Carousel,
    pub composer: Composer,
}

const REGULAR: Size = Size {
    height: 32.0,
    padding: 10.0,
    gap: SPACE.inline,
    icon: 16.0,
    font: TYPE.action,
};

const COMPACT: Size = Size {
    height: 28.0,
    padding: 8.0,
    gap: SPACE.inline,
    icon: 14.0,
    font: TYPE.body_strong,
};

const CAPTION: Text = Text {
    weight: 500.0,
    ..TYPE.small
};

const INITIALS: Text = Text {
    weight: 500.0,
    ..TYPE.input
};

pub const METRICS: Metrics = Metrics {
    regular: Sizes {
        control: REGULAR,
        field: TYPE.input,
        choice: Choice {
            mark: 16.0,
            dot: 6.0,
            track_width: 32.0,
            track_height: 18.0,
            font: TYPE.body,
        },
        action_width: 80.0,
        tab_rail: 96.0,
        menu_width: 176.0,
        menu_row: 26.0,
        select_width: 216.0,
        select_row: 28.0,
        slot: Slot {
            size: 36.0,
            gap: 6.0,
            break_gap: 10.0,
            font: Text {
                size: 16.0,
                line_height: 24.0,
                ..TYPE.input
            },
        },
        stars: Stars {
            size: 20.0,
            gap: 4.0,
        },
        file_input: FileInput {
            padding: 24.0,
            icon: 24.0,
            media: 40.0,
            inset: 8.0,
            gap: 8.0,
        },
    },
    compact: Sizes {
        control: COMPACT,
        field: TYPE.body,
        choice: Choice {
            mark: 14.0,
            dot: 5.0,
            track_width: 24.0,
            track_height: 14.0,
            font: TYPE.small,
        },
        action_width: 72.0,
        tab_rail: 88.0,
        menu_width: 158.0,
        menu_row: 23.0,
        select_width: 188.0,
        select_row: 24.0,
        slot: Slot {
            size: 28.0,
            gap: 6.0,
            break_gap: 8.0,
            font: TYPE.input,
        },
        stars: Stars {
            size: 16.0,
            gap: 2.0,
        },
        file_input: FileInput {
            padding: 16.0,
            icon: 20.0,
            media: 32.0,
            inset: 6.0,
            gap: 8.0,
        },
    },
    button: Buttons {
        xs: Size {
            height: 24.0,
            padding: 8.0,
            gap: 4.0,
            icon: 12.0,
            font: CAPTION,
        },
        sm: Size {
            padding: 10.0,
            gap: 4.0,
            ..COMPACT
        },
        lg: Size {
            height: 36.0,
            ..REGULAR
        },
    },
    panel: PANEL,
    tooltip: TOOLTIP,
    slider: SLIDER,
    progress: PROGRESS,
    toast: TOAST,
    badge: Badge {
        height: 20.0,
        padding: 8.0,
        icon_padding: 6.0,
        gap: 4.0,
        icon: 12.0,
        font: CAPTION,
    },
    kbd: Kbd {
        height: 20.0,
        padding: 4.0,
        gap: 4.0,
        font: CAPTION,
    },
    spinner: 16.0,
    skeleton: Skeleton {
        line: 12.0,
        gap: 10.0,
        band: 120.0,
        sweep: 3.0,
        pulse: 2.0,
        dim: 0.5,
    },
    avatar: Avatars {
        sm: Avatar {
            size: 24.0,
            badge: 8.0,
            font: CAPTION,
        },
        md: Avatar {
            size: 32.0,
            badge: 10.0,
            font: CAPTION,
        },
        lg: Avatar {
            size: 40.0,
            badge: 12.0,
            font: INITIALS,
        },
        overlap: 6.0,
        cutout: 2.0,
    },
    meter: Meter {
        track: PROGRESS.track,
        gap: PROGRESS.gap,
        fill: PROGRESS.fill,
        label: PROGRESS.label,
        value: PROGRESS.value,
    },
    disclosure: Disclosure {
        padding: 10.0,
        gap: 8.0,
        icon: 16.0,
        turn: Spring {
            seconds: 0.2,
            bounce: 0.0,
        },
        slide: Spring {
            seconds: 0.3,
            bounce: 0.0,
        },
        title: TYPE.action,
        content: TYPE.input,
    },
    scroll_area: ScrollArea {
        bar: 10.0,
        thumb: 6.0,
        inset: 2.0,
        least: 24.0,
        fade: 24.0,
    },
    separator: 1.0,
    list: List {
        padding: 4.0,
        height: 252.0,
        heading: CAPTION,
        empty: TYPE.input,
    },
    chip: Chip {
        height: 20.0,
        padding: 6.0,
        gap: 4.0,
        remove: 20.0,
        text: 48.0,
        font: CAPTION,
    },
    command: Command {
        width: 384.0,
        inset: 4.0,
        field: 40.0,
        row: 32.0,
        height: 288.0,
        empty: 32.0,
        top: 0.33,
    },
    hover_card: HoverCard {
        width: 256.0,
        padding: 10.0,
        gap: 4.0,
    },
    drawer: Drawer {
        width: 384.0,
        share: 0.75,
        room: 96.0,
        padding: 16.0,
        handle: [40.0, 4.0],
        enter: Spring {
            seconds: 0.45,
            bounce: 0.0,
        },
        exit: Spring {
            seconds: 0.25,
            bounce: 0.0,
        },
    },
    menubar: Bar {
        inset: 2.0,
        gap: 2.0,
        padding: 8.0,
    },
    toolbar: Bar {
        inset: 4.0,
        gap: 4.0,
        padding: 8.0,
    },
    divider: Divider {
        line: 1.0,
        hit: 10.0,
        grip: [6.0, 24.0],
    },
    tree: Tree {
        row: 28.0,
        padding: 8.0,
        gap: 6.0,
        indent: 16.0,
        icon: 16.0,
        font: TYPE.input,
    },
    table: Table {
        inset: 4.0,
        header: 32.0,
        row: 40.0,
        padding: 12.0,
        heading: CAPTION,
        cell: TYPE.input,
    },
    stepper: Stepper {
        mark: 24.0,
        icon: 14.0,
        inset: 4.0,
        gap: SPACE.stack,
        line: 1.0,
        least: 16.0,
        space: SPACE.card,
        number: CAPTION,
        title: TYPE.action,
        description: TYPE.body,
    },
    timeline: Timeline {
        dot: 8.0,
        disc: 24.0,
        icon: 14.0,
        line: 1.0,
        rest: 4.0,
        gap: SPACE.group,
        space: SPACE.section,
        title: TYPE.action,
        time: TYPE.small,
        content: TYPE.body,
        heading: CAPTION,
    },
    week: Week {
        inset: 4.0,
        header: 32.0,
        gutter: 56.0,
        hour: 48.0,
        day: 96.0,
        event: 20.0,
        padding: 6.0,
        gap: 1.0,
        now: 7.0,
        heading: CAPTION,
        title: CAPTION,
        time: TYPE.caption,
    },
    board: Board {
        width: 256.0,
        gap: 8.0,
        inset: 4.0,
        header: 32.0,
        padding: 12.0,
        heading: CAPTION,
        card: TYPE.input,
    },
    color_picker: ColorPicker {
        height: 140.0,
        thumb: 14.0,
        swatch: 20.0,
    },
    canvas: Canvas {
        step: 32.0,
        dot: 2.0,
        port: 10.0,
        handle: 8.0,
        link: 1.5,
        inset: 12.0,
    },
    carousel: Carousel {
        gap: 16.0,
        settle: 0.4,
        dot: 6.0,
        hit: 16.0,
    },
    composer: Composer {
        inset: 8.0,
        gap: 8.0,
        file: 216.0,
        rows: 8,
    },
};

impl Default for Metrics {
    fn default() -> Self {
        METRICS
    }
}
