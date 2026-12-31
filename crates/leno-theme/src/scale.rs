/// Glyph metrics in logical pixels. `weight` uses the numerical font weight scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Text {
    pub size: f32,
    pub weight: f32,
    pub line_height: f32,
    pub tracking: f32,
}

impl Text {
    pub const fn new(size: f32, weight: f32, line_height: f32, tracking: f32) -> Self {
        Self {
            size,
            weight,
            line_height,
            tracking,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Typography {
    pub caption: Text,
    pub small: Text,
    pub body: Text,
    pub body_strong: Text,
    pub action: Text,
    pub input: Text,
    pub title: Text,
    pub heading: Text,
}

pub const TYPE: Typography = Typography {
    caption: Text::new(11.0, 400.0, 14.0, 0.06),
    small: Text::new(12.0, 400.0, 16.0, 0.0),
    body: Text::new(13.0, 400.0, 18.0, -0.04),
    body_strong: Text::new(13.0, 500.0, 18.0, -0.04),
    action: Text::new(14.0, 500.0, 20.0, -0.08),
    input: Text::new(14.0, 400.0, 20.0, -0.06),
    title: Text::new(15.0, 600.0, 20.0, -0.12),
    heading: Text::new(20.0, 600.0, 26.0, -0.25),
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub tight: f32,
    pub inline: f32,
    pub stack: f32,
    pub group: f32,
    pub card: f32,
    pub section: f32,
}

pub const SPACE: Spacing = Spacing {
    tight: 2.0,
    inline: 6.0,
    stack: 8.0,
    group: 12.0,
    card: 16.0,
    section: 20.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub dialog: f32,
}

pub const RADIUS: Radii = Radii {
    xs: 2.0,
    sm: 4.0,
    md: 6.0,
    lg: 8.0,
    xl: 10.0,
    dialog: 16.0,
};

/// Concentric radius for a child sharing its parent's corners.
pub const fn inner_radius(outer: f32, inset: f32) -> f32 {
    (outer - inset.max(0.0)).max(0.0)
}

/// Control dimensions in logical pixels. Padding is per horizontal edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    pub height: f32,
    pub padding: f32,
    pub radius: f32,
    pub gap: f32,
    pub icon: f32,
    pub font: Text,
}

/// Shared dimensions for popovers and dialogs, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panels {
    pub dialog_width: f32,
    pub dialog_fraction: f32,
    pub popover_width: f32,
    pub popover_inset: f32,
    pub popover_action_height: f32,
    pub popover_action_width: f32,
    pub media_size: f32,
    pub description_gap: f32,
}

pub const PANEL: Panels = Panels {
    dialog_width: 384.0,
    dialog_fraction: 0.9,
    popover_width: 248.0,
    popover_inset: 10.0,
    popover_action_height: 26.0,
    popover_action_width: 60.0,
    media_size: 40.0,
    description_gap: 4.0,
};

/// Dimensions of a tooltip bubble, in logical pixels. `gap` separates it from the trigger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tooltip {
    pub max_width: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub gap: f32,
    pub font: Text,
}

pub const TOOLTIP: Tooltip = Tooltip {
    max_width: 320.0,
    padding_x: 10.0,
    padding_y: 6.0,
    gap: 4.0,
    font: TYPE.small,
};

/// Dimensions of a slider, in logical pixels. Thumbs stop at the track's ends.
/// `reach` extends each thumb's hit area on every side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slider {
    pub track: f32,
    pub thumb: f32,
    pub reach: f32,
}

impl Slider {
    /// Space between a thumb's center and the track's ends.
    pub const fn inset(self) -> f32 {
        self.thumb / 2.0
    }

    /// Side of a thumb's square hit area.
    pub const fn hit(self) -> f32 {
        self.thumb + self.reach * 2.0
    }
}

pub const SLIDER: Slider = Slider {
    track: 4.0,
    thumb: 12.0,
    reach: 8.0,
};

/// Dimensions and timing of a progress bar. `sweep` and `pulse` are the seconds
/// one indeterminate cycle takes, with and without travel. `bar` is the moving
/// bar's fraction of the track, and `dim` the pulse's lowest opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub track: f32,
    pub gap: f32,
    pub bar: f32,
    pub sweep: f32,
    pub pulse: f32,
    pub dim: f32,
    pub fill: Spring,
    pub label: Text,
    pub value: Text,
}

pub const PROGRESS: Progress = Progress {
    track: 4.0,
    gap: SPACE.stack,
    bar: 0.25,
    sweep: 1.2,
    pulse: 2.0,
    dim: 0.35,
    fill: Spring {
        seconds: 0.3,
        bounce: 0.0,
    },
    label: TYPE.body_strong,
    value: TYPE.body,
};

/// Dimensions and motion of toasts, in logical pixels and seconds.
///
/// `gap` separates expanded toasts and `peek` collapsed ones. Each toast behind
/// the front loses `shrink` of its scale. A leaving toast moves by `travel`
/// times its size. Before layout, assume `estimate` for a toast's height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toast {
    pub width: f32,
    pub inset: f32,
    pub padding: f32,
    pub content_gap: f32,
    pub icon: f32,
    pub gap: f32,
    pub peek: f32,
    pub shrink: f32,
    pub estimate: f32,
    pub travel: f32,
    pub stack: Spring,
    pub back: Spring,
    pub fade: f32,
    pub pulse: Spring,
    pub pulse_scale: f32,
    pub pulse_hold: f32,
    pub title: Text,
    pub description: Text,
}

pub const TOAST: Toast = Toast {
    width: 360.0,
    inset: 16.0,
    padding: 12.0,
    content_gap: 10.0,
    icon: 16.0,
    gap: 12.0,
    peek: 12.0,
    shrink: 0.1,
    estimate: 64.0,
    travel: 1.5,
    stack: Spring {
        seconds: 0.45,
        bounce: 0.0,
    },
    back: Spring {
        seconds: 0.3,
        bounce: 0.0,
    },
    fade: 0.25,
    pulse: Spring {
        seconds: 0.14,
        bounce: 0.0,
    },
    pulse_scale: 1.04,
    pulse_hold: 0.1,
    title: TYPE.body_strong,
    description: TYPE.body,
};

/// Dimensions and label typography for checkboxes, radios and switches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub mark: f32,
    pub dot: f32,
    pub track_width: f32,
    pub track_height: f32,
    pub font: Text,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    #[default]
    Regular,
    Compact,
}

impl Density {
    pub const fn new(compact: bool) -> Self {
        if compact {
            Self::Compact
        } else {
            Self::Regular
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub width: f32,
    pub offset: f32,
    pub field_width: f32,
}

pub const FOCUS: Focus = Focus {
    width: 2.0,
    offset: 1.0,
    field_width: 3.0,
};

/// Opacity multiplier for visibly disabled controls.
pub const DISABLED: f32 = 0.45;

/// Geometry of a shadow cast straight down. Select the color from the palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    pub field: Shadow,
    pub button: Shadow,
    pub popup_near: Shadow,
    pub popup_far: Shadow,
    pub modal_near: Shadow,
    pub modal_far: Shadow,
}

pub const SHADOW: Shadows = Shadows {
    field: Shadow {
        y: 2.0,
        blur: 2.0,
        spread: -1.0,
    },
    button: Shadow {
        y: 1.0,
        blur: 2.0,
        spread: 0.0,
    },
    modal_near: Shadow {
        y: 2.0,
        blur: 4.0,
        spread: -1.0,
    },
    modal_far: Shadow {
        y: 16.0,
        blur: 40.0,
        spread: -8.0,
    },
    popup_near: Shadow {
        y: 1.0,
        blur: 2.0,
        spread: -0.5,
    },
    popup_far: Shadow {
        y: 4.0,
        blur: 12.0,
        spread: -2.0,
    },
};

/// Spring targets expressed as a perceptual duration and a bounce fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub seconds: f32,
    pub bounce: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub control: Spring,
    pub indicator: Spring,
    pub overlay: Spring,
    pub modal: Spring,
    pub exit: Spring,
    pub enter_scale: f32,
    pub mark_scale: f32,
}

/// Maximum travel time in seconds for the tab indicator.
pub const INDICATOR_DURATION: f32 = 0.23;

const CONTROL_SPRING: Spring = Spring {
    seconds: 0.16,
    bounce: 0.0,
};

pub const MOTION: Motion = Motion {
    control: CONTROL_SPRING,
    indicator: CONTROL_SPRING,
    overlay: Spring {
        seconds: 0.10,
        bounce: 0.0,
    },
    modal: Spring {
        seconds: 0.10,
        bounce: 0.0,
    },
    exit: Spring {
        seconds: 0.08,
        bounce: 0.0,
    },
    enter_scale: 0.95,
    mark_scale: 0.6,
};

/// One turn of the busy indicator in seconds, before applying the view's motion scale.
pub const SPINNER_PERIOD: f32 = 0.9;
