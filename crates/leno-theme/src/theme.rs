use crate::{
    Color, Control, Density, INDICATOR_DURATION, METRICS, Metrics, Palette, RADIUS, Radii, Sizes,
};
use core::ops::{Deref, DerefMut};

/// Per-view style. Color roles remain accessible directly on the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme<C = Color> {
    pub colors: Palette<C>,
    pub density: Density,
    pub radii: Radii,
    pub metrics: Metrics,
    motion_scale: f32,
}

impl<C> Theme<C> {
    pub const fn new(colors: Palette<C>) -> Self {
        Self {
            colors,
            density: Density::Regular,
            radii: RADIUS,
            metrics: METRICS,
            motion_scale: 1.0,
        }
    }

    /// Override the default density for controls in this view.
    #[must_use]
    pub fn with_density(mut self, density: Density) -> Self {
        self.density = density;
        self
    }

    #[must_use]
    pub fn with_radii(mut self, radii: Radii) -> Self {
        self.radii = radii;
        self
    }

    /// Multiply transition durations. Zero disables motion. Invalid values restore defaults.
    #[must_use]
    pub fn with_motion_scale(mut self, scale: f32) -> Self {
        self.motion_scale = if scale.is_finite() && scale >= 0.0 {
            scale
        } else {
            1.0
        };
        self
    }

    pub const fn motion_scale(&self) -> f32 {
        self.motion_scale
    }

    /// Tab indicator travel time in seconds. Reduced motion can shorten it.
    pub const fn indicator_duration(&self) -> f32 {
        INDICATOR_DURATION * self.motion_scale.min(1.0)
    }

    /// Metrics for a control using this view's density and corners.
    pub const fn control(&self) -> Control {
        let radius = match self.density {
            Density::Regular => self.radii.lg,
            Density::Compact => self.radii.md,
        };
        self.sizes().control.control(radius)
    }

    /// Dimensions at this view's density.
    pub const fn sizes(&self) -> &Sizes {
        match self.density {
            Density::Regular => &self.metrics.regular,
            Density::Compact => &self.metrics.compact,
        }
    }

    /// Outer height of a text area showing `rows` lines. One row matches an input.
    pub fn textarea_height(&self, rows: u16) -> f32 {
        let line = self.sizes().field.line_height;
        self.control().height + f32::from(rows.max(1) - 1) * line
    }

    /// Convert the palette to a renderer's color type without resetting view settings.
    pub fn map<D>(self, project: impl FnMut(C) -> D) -> Theme<D> {
        Theme {
            colors: self.colors.map(project),
            density: self.density,
            radii: self.radii,
            metrics: self.metrics,
            motion_scale: self.motion_scale,
        }
    }
}

impl<C: Clone> Theme<C> {
    #[must_use]
    pub fn with_accent(mut self, fill: C, hover: C, foreground: C) -> Self {
        self.colors = self.colors.with_accent(fill, hover, foreground);
        self
    }

    #[must_use]
    pub fn with_focus(mut self, border: C, halo: C) -> Self {
        self.colors = self.colors.with_focus(border, halo);
        self
    }
}

impl<C> From<Palette<C>> for Theme<C> {
    fn from(colors: Palette<C>) -> Self {
        Self::new(colors)
    }
}

impl<C> Deref for Theme<C> {
    type Target = Palette<C>;

    fn deref(&self) -> &Self::Target {
        &self.colors
    }
}

impl<C> DerefMut for Theme<C> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.colors
    }
}
