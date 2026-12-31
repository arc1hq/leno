// SPDX-License-Identifier: MIT-0

//! Actions in one bar with a single Tab stop.

use gpui::{
    AnyElement, App, ClickEvent, Div, Role, SharedString, Stateful, StyleRefinement, Window, div,
    prelude::*, px,
};
use leno_gpui::toolbar::{Item as Stop, Orientation, Stops, Toolbar as Bind};

use super::{
    bar,
    button::ButtonKind,
    controls::Controls,
    separator::Separator,
    style::{Theme, restyle},
    theme::{DISABLED, Density, inner_radius},
};

type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Change = Box<dyn Fn(&bool, &mut Window, &mut App)>;

enum Action {
    Button(ButtonKind, Press),
    Toggle(bool, Change),
}

/// One control in the bar. Its key also identifies it in the view.
#[must_use]
pub struct Item {
    key: SharedString,
    label: SharedString,
    icon: Option<AnyElement>,
    enabled: bool,
    action: Action,
}

impl Item {
    pub fn button(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self::new(
            key.into(),
            label.into(),
            Action::Button(ButtonKind::Ghost, Box::new(on_click)),
        )
    }

    /// A button that stays pressed. The handler receives the proposed value.
    pub fn toggle(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        pressed: bool,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self::new(
            key.into(),
            label.into(),
            Action::Toggle(pressed, Box::new(on_change)),
        )
    }

    fn new(key: SharedString, label: SharedString, action: Action) -> Self {
        Self {
            key,
            label,
            icon: None,
            enabled: true,
            action,
        }
    }

    /// Place a decorative icon before the label.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Change the look of a button. A toggle keeps its own.
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        if let Action::Button(look, _) = &mut self.action {
            *look = kind;
        }
        self
    }

    fn face(self, controls: &Controls) -> Stateful<Div> {
        let Self {
            key,
            label,
            icon,
            action,
            ..
        } = self;
        match (action, icon) {
            (Action::Button(kind, press), None) => controls.button(key, label, kind, press),
            (Action::Button(kind, press), Some(icon)) => {
                controls.button_with_icon(key, label, kind, icon, press)
            }
            (Action::Toggle(on, change), None) => controls.toggle(key, label, on, change),
            (Action::Toggle(on, change), Some(icon)) => {
                controls.toggle_with_icon(key, label, on, icon, change)
            }
        }
    }
}

enum Part {
    Item(Item),
    Group(SharedString, Vec<Item>),
    Separator,
}

/// A bar of buttons and toggles. The arrow keys, Home and End move focus.
#[must_use]
pub struct Toolbar {
    theme: Theme,
    key: SharedString,
    name: SharedString,
    orientation: Orientation,
    rtl: bool,
    disabled: bool,
    parts: Vec<Part>,
    item_style: StyleRefinement,
}

impl Toolbar {
    pub fn new(theme: Theme, key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            theme,
            key: key.into(),
            name: name.into(),
            orientation: Orientation::Horizontal,
            rtl: false,
            disabled: false,
            parts: Vec::new(),
            item_style: StyleRefinement::default(),
        }
    }

    /// Stack the controls. Up and Down then move focus.
    pub fn vertical(mut self) -> Self {
        self.orientation = Orientation::Vertical;
        self
    }

    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = rtl;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn density(mut self, density: Density) -> Self {
        self.theme.density = density;
        self
    }

    pub fn compact(self, compact: bool) -> Self {
        self.density(Density::new(compact))
    }

    /// Add an action. Use [`Self::item`] to give it an icon or disable it.
    pub fn button(
        self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.item(Item::button(key, label, on_click))
    }

    /// Add a button that stays pressed. The handler receives the proposed value.
    pub fn toggle(
        self,
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        pressed: bool,
        on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.item(Item::toggle(key, label, pressed, on_change))
    }

    pub fn item(mut self, item: Item) -> Self {
        self.parts.push(Part::Item(item));
        self
    }

    /// Name controls that belong together, such as a group of toggles.
    pub fn group(
        mut self,
        name: impl Into<SharedString>,
        items: impl IntoIterator<Item = Item>,
    ) -> Self {
        let items = items.into_iter().collect();
        self.parts.push(Part::Group(name.into(), items));
        self
    }

    /// Add a line between groups of controls.
    pub fn separator(mut self) -> Self {
        self.parts.push(Part::Separator);
        self
    }

    /// Restyle every control.
    pub fn style_item(mut self, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.item_style = style(self.item_style);
        self
    }

    fn line(&self) -> Div {
        let line = div().flex().gap(px(self.theme.metrics.toolbar.gap));
        match self.orientation {
            Orientation::Vertical => line.flex_col().items_stretch(),
            Orientation::Horizontal if self.rtl => {
                line.flex_row_reverse().flex_wrap().items_center()
            }
            Orientation::Horizontal => line.flex_wrap().items_center(),
        }
    }

    pub fn build(mut self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let m = self.theme.metrics.toolbar;
        let radius = self.theme.radii.xl;
        let parts = std::mem::take(&mut self.parts);
        let mut stops = Vec::new();
        for part in &parts {
            let items = match part {
                Part::Item(item) => std::slice::from_ref(item),
                Part::Group(_, items) => items,
                Part::Separator => &[],
            };
            stops.extend(items.iter().map(|item| Stop {
                key: item.key.clone(),
                enabled: item.enabled && !self.disabled,
            }));
        }
        let stops = Bind::new(self.key.clone())
            .orientation(self.orientation)
            .rtl(self.rtl)
            .stops(&stops, window, cx);
        let mut at = 0;
        let mut children = Vec::new();
        for part in parts {
            children.push(match part {
                Part::Item(item) => self.nest(item, &stops, &mut at).into_any_element(),
                Part::Group(name, items) => {
                    let line = self.line().id(name.clone()).role(Role::Group);
                    let items = items.into_iter();
                    line.aria_label(name)
                        .children(items.map(|item| self.nest(item, &stops, &mut at)))
                        .into_any_element()
                }
                Part::Separator => match self.orientation {
                    Orientation::Horizontal => Separator::vertical(self.theme).build().m(px(m.gap)),
                    Orientation::Vertical => {
                        Separator::horizontal(self.theme).build().my(px(m.gap))
                    }
                }
                .id(("separator", children.len()))
                .into_any_element(),
            });
        }
        let key = self.key.clone();
        let line = self
            .line()
            .id(self.key.clone())
            .debug_selector(move || key.to_string())
            .self_start()
            .max_w_full()
            .p(px(m.inset))
            .when(self.disabled, |el| el.opacity(DISABLED));
        let line = bar::well(line, &self.theme, radius);
        stops.root(line, self.name).children(children)
    }

    fn nest(&self, item: Item, stops: &Stops, at: &mut usize) -> Stateful<Div> {
        let m = self.theme.metrics.toolbar;
        let key = item.key.clone();
        let enabled = item.enabled && !self.disabled;
        // The gap in a focus ring shows what is behind the button: the bar.
        let mut on_track = self.theme;
        on_track.colors.bg = self.theme.bg.blend(self.theme.tab_track);
        let face = item
            .face(&Controls::new(on_track).disabled(!enabled))
            .debug_selector(move || key.to_string())
            .flex_none()
            .px(px(m.padding))
            .rounded(px(inner_radius(self.theme.radii.xl, m.inset)))
            // The bar is dimmed as a whole.
            .when(self.disabled, |el| el.opacity(1.))
            // Buttons place themselves at the start, but a column stretches them.
            .when(self.orientation == Orientation::Vertical, |el| {
                el.self_stretch()
            });
        let face = stops.bind(*at, restyle(face, &self.item_style));
        *at += 1;
        face
    }
}
