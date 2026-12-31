// Adapted from the UI SDK core and changed for Leno, with its tests. See LICENSE-ui-sdk.
use crate::behavior::focus::{self, Initial};
use crate::behavior::hover::Delays;
use crate::behavior::layer::Layer;
use crate::{Modal, Ms, Reason, Side};

use super::geometry::{Align, PlacementSide, Position};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Preset {
    #[default]
    Popover,
    Dialog,
    AlertDialog,
    Drawer,
    Tooltip,
    HoverCard,
    Menu,
    Select,
    Combobox,
    TriggerMenu,
    DatePicker,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presentation {
    #[default]
    Popover,
    Dialog,
    Sheet,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentationSetting {
    #[default]
    Default,
    Sheet,
    Auto,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModalEffects {
    pub consume_outside: bool,
    pub trap_focus: bool,
    pub inert_and_lock: bool,
}

impl ModalEffects {
    pub const POINTER: Self = Self {
        consume_outside: true,
        trap_focus: false,
        inert_and_lock: false,
    };
}

impl From<Modal> for ModalEffects {
    fn from(modal: Modal) -> Self {
        Self {
            consume_outside: modal == Modal::On,
            trap_focus: modal != Modal::Off,
            inert_and_lock: modal == Modal::On,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Close,
    Flow,
    Trap,
    Native,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blur {
    Always,
    ExternalFrame,
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside {
    Down,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Dialog,
    AlertDialog,
    Tooltip,
    Menu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Name {
    Title,
    Trigger,
    TriggerText,
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerPolicy {
    pub preset: Preset,
    pub modal: ModalEffects,
    pub tab: Tab,
    pub blur: Blur,
    pub outside: Outside,
}

impl LayerPolicy {
    pub fn layer<K>(self, key: K) -> Layer<K> {
        let layer = Layer::transient(key).modal(self.modal.consume_outside);
        if self.preset.passive() {
            layer.peek()
        } else {
            layer
        }
    }

    pub fn blocks_shortcuts(self) -> bool {
        self.preset.dialog() && self.modal.inert_and_lock
    }

    pub fn keep_trigger(self) -> bool {
        !self.preset.dialog()
    }

    pub fn shield(self) -> bool {
        self.preset.dialog()
    }

    pub fn takes_back(self) -> bool {
        !self.preset.passive()
    }

    pub fn dismiss_on_focus_loss(self) -> bool {
        self.tab == Tab::Flow && !self.preset.dialog()
    }
}

impl Preset {
    pub fn dialog(self) -> bool {
        matches!(self, Self::Dialog | Self::AlertDialog | Self::Drawer)
    }

    pub fn passive(self) -> bool {
        matches!(self, Self::Tooltip | Self::HoverCard)
    }

    pub fn press(self) -> bool {
        self.dialog() || self == Self::Popover
    }

    pub fn role(self) -> Option<Role> {
        match self {
            Self::Dialog | Self::Drawer | Self::Popover => Some(Role::Dialog),
            Self::AlertDialog => Some(Role::AlertDialog),
            Self::Tooltip => Some(Role::Tooltip),
            Self::Menu => Some(Role::Menu),
            Self::HoverCard
            | Self::Combobox
            | Self::Select
            | Self::DatePicker
            | Self::TriggerMenu => None,
        }
    }

    pub fn name(self, titled: Option<bool>, named: bool) -> Option<Name> {
        if self.dialog() {
            return Some(if titled == Some(false) {
                Name::TriggerText
            } else {
                Name::Title
            });
        }
        (self == Self::Popover).then_some(if titled == Some(true) {
            Name::Title
        } else if named {
            Name::Own
        } else {
            Name::Trigger
        })
    }

    pub fn presentation(self, setting: PresentationSetting, small_touch: bool) -> Presentation {
        let sheet = setting == PresentationSetting::Sheet
            || (setting == PresentationSetting::Auto && small_touch);
        if sheet
            && matches!(
                self,
                Self::Popover
                    | Self::Dialog
                    | Self::Menu
                    | Self::Select
                    | Self::Combobox
                    | Self::DatePicker
            )
        {
            Presentation::Sheet
        } else if self == Self::Dialog {
            Presentation::Dialog
        } else {
            Presentation::Popover
        }
    }

    pub fn modal(self, presentation: Presentation) -> ModalEffects {
        if self == Self::Dialog
            || (presentation == Presentation::Sheet
                && matches!(self, Self::Popover | Self::Select | Self::Combobox))
        {
            Modal::On.into()
        } else if self == Self::Select {
            ModalEffects::POINTER
        } else {
            Modal::Off.into()
        }
    }

    pub fn policy(self, modal: ModalEffects) -> LayerPolicy {
        let tab = match self {
            Self::Menu | Self::Select => Tab::Close,
            Self::Combobox | Self::Tooltip | Self::TriggerMenu => Tab::Native,
            Self::HoverCard => Tab::Flow,
            Self::Popover | Self::Dialog | Self::AlertDialog | Self::Drawer | Self::DatePicker => {
                if modal.trap_focus {
                    Tab::Trap
                } else {
                    Tab::Flow
                }
            }
        };
        let blur = match self {
            Self::Popover | Self::DatePicker => Blur::ExternalFrame,
            Self::Dialog | Self::AlertDialog | Self::Drawer => Blur::Never,
            Self::Tooltip
            | Self::HoverCard
            | Self::Menu
            | Self::Select
            | Self::Combobox
            | Self::TriggerMenu => Blur::Always,
        };
        let outside = if self.dialog() {
            Outside::Release
        } else {
            Outside::Down
        };
        LayerPolicy {
            preset: self,
            modal,
            tab,
            blur,
            outside,
        }
    }

    pub fn delays(self) -> Delays {
        Delays {
            open: if self.passive() { Ms(600) } else { Ms(300) },
            close: if self == Self::HoverCard {
                Ms(300)
            } else {
                Ms::ZERO
            },
        }
    }

    pub fn position(self) -> Option<Position> {
        (!self.dialog()).then_some(Position {
            side: PlacementSide::Physical(if self == Self::Tooltip {
                Side::Top
            } else {
                Side::Bottom
            }),
            align: Align::Center,
            ..Position::default()
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    Mouse,
    Touch,
    Pen,
    Keyboard,
    Virtual,
    Agent,
    #[default]
    Programmatic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Opener {
    Pointer,
    Touch,
    Keyboard,
    Hover,
    Initial,
    #[default]
    Imperative,
}

impl From<Source> for Opener {
    fn from(source: Source) -> Self {
        match source {
            Source::Mouse | Source::Pen => Opener::Pointer,
            Source::Touch => Opener::Touch,
            Source::Keyboard | Source::Virtual => Opener::Keyboard,
            Source::Agent | Source::Programmatic => Opener::Imperative,
        }
    }
}

impl Opener {
    pub fn initial(self, preset: Preset, focusable: bool) -> Initial {
        if preset.passive()
            || matches!(preset, Preset::Combobox | Preset::TriggerMenu)
            || self == Self::Hover
            || (self == Self::Initial && !preset.dialog())
        {
            Initial::Stay
        } else if self == Self::Touch {
            Initial::Popup
        } else {
            focus::initial(Reason::Imperative, focusable)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Popup(Reason),
    WindowBlur,
    Back,
    AnchorHidden,
    Unmount,
}

impl From<Reason> for Cause {
    fn from(reason: Reason) -> Self {
        Self::Popup(reason)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Attempt,
    Silent,
}

impl Cause {
    pub fn refusal(self, dismissible: bool) -> Option<Refusal> {
        if dismissible {
            return None;
        }
        match self {
            Self::WindowBlur | Self::Popup(Reason::FocusOut) => Some(Refusal::Silent),
            Self::Back | Self::Popup(Reason::EscapeKey | Reason::OutsidePress | Reason::Swipe) => {
                Some(Refusal::Attempt)
            }
            Self::AnchorHidden | Self::Unmount | Self::Popup(_) => None,
        }
    }

    pub fn reason(self) -> Reason {
        match self {
            Self::Popup(reason) => reason,
            Self::WindowBlur => Reason::FocusOut,
            Self::AnchorHidden | Self::Back | Self::Unmount => Reason::Imperative,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReturnMode {
    #[default]
    Now,
    AfterRelease,
    UnlessMoved,
    None,
}

pub fn outside_focus(phase: Outside, focusable: bool, consumed: bool) -> ReturnMode {
    if focusable && !consumed {
        ReturnMode::None
    } else if phase == Outside::Down {
        ReturnMode::AfterRelease
    } else {
        ReturnMode::Now
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabStop {
    Trigger,
    Popup,
    Item(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    Native,
    Close,
    Focus(TabStop),
    AfterTrigger,
}

impl Tab {
    pub fn action(self, from: TabStop, count: usize, backwards: bool) -> TabAction {
        if from == TabStop::Trigger {
            return if self == Self::Flow && !backwards {
                TabAction::Focus(if count == 0 {
                    TabStop::Popup
                } else {
                    TabStop::Item(0)
                })
            } else {
                TabAction::Native
            };
        }
        let first = count == 0 || from == TabStop::Popup || from == TabStop::Item(0);
        let last = count == 0 || from == TabStop::Item(count.saturating_sub(1));
        match self {
            Self::Close => TabAction::Close,
            Self::Flow if backwards && first => TabAction::Focus(TabStop::Trigger),
            Self::Flow if !backwards && last => TabAction::AfterTrigger,
            Self::Trap if count == 0 => TabAction::Focus(TabStop::Popup),
            Self::Trap if backwards && first => TabAction::Focus(TabStop::Item(count - 1)),
            Self::Trap if !backwards && last => TabAction::Focus(TabStop::Item(0)),
            Self::Flow | Self::Trap | Self::Native => TabAction::Native,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReturnTargets<K> {
    pub trigger: Option<K>,
    pub fallback: Option<K>,
    pub previous_first: bool,
}

impl<K> ReturnTargets<K> {
    pub fn resolve<'a>(
        &'a self,
        previous: Option<&'a K>,
        inherited: Option<&'a K>,
        nearby: Option<&'a K>,
        mut usable: impl FnMut(&K) -> bool,
    ) -> Option<&'a K> {
        let trigger = self.trigger.as_ref();
        let fallback = self.fallback.as_ref();
        let chain = if self.previous_first {
            [previous, inherited, trigger, nearby, fallback]
        } else {
            [trigger, previous, inherited, nearby, fallback]
        };
        chain.into_iter().flatten().find(|target| usable(target))
    }
}
