/// Straight-alpha color. The low 24 bits of `rgb` are encoded sRGB, in 0xRRGGBB order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub rgb: u32,
    pub alpha: f32,
}

impl Color {
    pub const fn srgb(rgb: u32) -> Self {
        Self {
            rgb: rgb & 0xff_ff_ff,
            alpha: 1.0,
        }
    }

    /// Mask the RGB channels and clamp opacity before projecting a raw swatch.
    #[must_use]
    pub const fn normalized(self) -> Self {
        Self::srgb(self.rgb).alpha(self.alpha)
    }

    /// Replace opacity. NaN resolves to transparent.
    #[must_use]
    pub const fn alpha(self, alpha: f32) -> Self {
        Self {
            alpha: alpha.max(0.0).min(1.0),
            ..self
        }
    }
}

const BLACK: Color = Color::srgb(0);
const WHITE: Color = Color::srgb(0xff_ff_ff);
const RED: Color = Color::srgb(0xb9_25_2e);
const RED_LIGHT: Color = Color::srgb(0xff_90_90);
const GREEN: Color = Color::srgb(0x00_7a_55);
const GREEN_LIGHT: Color = Color::srgb(0x00_d4_92);
const BLUE: Color = Color::srgb(0x00_a6_f4);
const BLUE_LIGHT: Color = Color::srgb(0x00_bc_ff);
const AMBER: Color = Color::srgb(0xfe_9a_00);
const AMBER_LIGHT: Color = Color::srgb(0xff_b9_00);

macro_rules! palette {
    ($($name:ident: ($light:expr, $dark:expr),)*) => {
        /// Semantic roles for neutral surfaces, controls, fields and overlays.
        /// Use [`Self::map`] to convert every role, including translucent layers.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Palette<C = Color> {
            $(pub $name: C,)*
        }

        impl Palette<Color> {
            pub const fn new(dark: bool) -> Self {
                Self {
                    $($name: if dark { $dark } else { $light },)*
                }
            }
        }

        impl<C> Palette<C> {
            pub fn map<D>(self, mut project: impl FnMut(C) -> D) -> Palette<D> {
                Palette {
                    $($name: project(self.$name),)*
                }
            }
        }
    };
}

palette! {
    transparent: (BLACK.alpha(0.), BLACK.alpha(0.)),
    bg: (WHITE, Color::srgb(0x1c_1c_1c)),
    surface: (WHITE, Color::srgb(0x2a_2a_2a)),
    ink: (Color::srgb(0x17_17_17), Color::srgb(0xed_ed_ed)),
    muted: (Color::srgb(0x6b_6b_6b), Color::srgb(0xa1_a1_a1)),
    border: (BLACK.alpha(0.14), WHITE.alpha(0.11)),
    soft: (Color::srgb(0xf5_f5_f5), Color::srgb(0x26_26_26)),
    well: (Color::srgb(0xe5_e5_e5), Color::srgb(0x37_37_37)),
    tab_track: (BLACK.alpha(0.04), BLACK.alpha(0.28)),
    tab_inset: (BLACK.alpha(0.06), BLACK.alpha(0.25)),
    tab_edge: (BLACK.alpha(0.10), BLACK.alpha(0.60)),
    tab_drop: (BLACK.alpha(0.08), BLACK.alpha(0.45)),
    well_hover: (Color::srgb(0xda_da_da), Color::srgb(0x40_40_40)),
    accent: (Color::srgb(0x17_17_17), Color::srgb(0xed_ed_ed)),
    on_accent: (WHITE, Color::srgb(0x17_17_17)),
    accent_hover: (Color::srgb(0x38_38_38), Color::srgb(0xd4_d4_d4)),
    danger: (Color::srgb(0xff_f6_f5), Color::srgb(0x39_28_2b)),
    on_danger: (RED, RED_LIGHT),
    error: (RED, RED_LIGHT),
    success: (GREEN, GREEN_LIGHT),
    info: (Color::srgb(0x00_69_a6), Color::srgb(0x75_d0_ff)),
    warning: (Color::srgb(0x94_4e_00), Color::srgb(0xff_c8_4b)),
    error_soft: (RED.alpha(0.06), RED_LIGHT.alpha(0.06)),
    error_edge: (RED.alpha(0.25), RED_LIGHT.alpha(0.25)),
    success_soft: (GREEN.alpha(0.06), GREEN_LIGHT.alpha(0.06)),
    success_edge: (GREEN.alpha(0.25), GREEN_LIGHT.alpha(0.25)),
    info_soft: (BLUE.alpha(0.06), BLUE_LIGHT.alpha(0.06)),
    info_edge: (BLUE.alpha(0.25), BLUE_LIGHT.alpha(0.25)),
    warning_soft: (AMBER.alpha(0.07), AMBER_LIGHT.alpha(0.06)),
    warning_edge: (AMBER.alpha(0.30), AMBER_LIGHT.alpha(0.25)),
    focus: (BLACK.alpha(0.50), WHITE.alpha(0.54)),
    hover: (BLACK.alpha(0.045), WHITE.alpha(0.06)),

    pressed: (Color::srgb(0xe8_e8_e8), Color::srgb(0x38_38_38)),
    sheen: (WHITE.alpha(0.70), WHITE.alpha(0.06)),
    scroll_thumb: (BLACK.alpha(0.18), WHITE.alpha(0.20)),
    scroll_thumb_hover: (BLACK.alpha(0.34), WHITE.alpha(0.36)),

    choice_edge: (Color::srgb(0x8f_8f_8f), Color::srgb(0x74_74_74)),
    choice_hover: (Color::srgb(0x63_63_63), Color::srgb(0x9b_9b_9b)),
    choice_shadow: (BLACK.alpha(0.06), BLACK.alpha(0.06)),
    thumb: (WHITE, WHITE),
    thumb_shadow: (BLACK.alpha(0.04), BLACK.alpha(0.30)),
    thumb_ring: (BLACK.alpha(0.06), BLACK.alpha(0.06)),
    thumb_shade: (BLACK.alpha(0.03), BLACK.alpha(0.03)),
    thumb_edge: (BLACK.alpha(0.08), BLACK.alpha(0.08)),
    thumb_edge_hover: (BLACK.alpha(0.24), BLACK.alpha(0.24)),
    groove: (BLACK.alpha(0.035), BLACK.alpha(0.18)),

    field: (WHITE, WHITE.alpha(0.045)),
    field_edge: (BLACK.alpha(0.10), WHITE.alpha(0.08)),
    field_hover: (BLACK.alpha(0.16), WHITE.alpha(0.14)),
    field_focus: (Color::srgb(0x80_80_80), Color::srgb(0x80_80_80)),
    field_ring: (BLACK.alpha(0.06), WHITE.alpha(0.12)),
    field_shadow: (BLACK.alpha(0.06), BLACK.alpha(0.24)),
    field_error: (RED.alpha(0.70), RED_LIGHT.alpha(0.70)),
    field_error_ring: (RED.alpha(0.14), RED_LIGHT.alpha(0.20)),
    chip: (Color::srgb(0xf0_f0_f0), Color::srgb(0x36_36_36)),

    key_top: (BLACK.alpha(0.0), WHITE.alpha(0.03)),
    key_bottom: (BLACK.alpha(0.016), WHITE.alpha(0.0)),
    key_edge: (BLACK.alpha(0.16), BLACK.alpha(0.16)),
    key_highlight: (WHITE.alpha(0.80), WHITE.alpha(0.16)),
    key_drop: (BLACK.alpha(0.04), BLACK.alpha(0.30)),
    key_surface: (WHITE, Color::srgb(0x30_30_30)),
    key_hover: (BLACK.alpha(0.024), WHITE.alpha(0.038)),
    primary_hover: (WHITE.alpha(0.07), Color::srgb(0x17_17_17).alpha(0.07)),
    danger_top: (BLACK.alpha(0.0), WHITE.alpha(0.045)),
    danger_bottom: (BLACK.alpha(0.024), WHITE.alpha(0.0)),
    danger_edge: (RED.alpha(0.32), BLACK.alpha(0.16)),
    danger_highlight: (WHITE.alpha(0.80), RED_LIGHT.alpha(0.30)),
    danger_hover: (RED.alpha(0.06), RED_LIGHT.alpha(0.06)),
    primary_top: (Color::srgb(0x29_29_29), Color::srgb(0xf2_f2_f2)),
    primary_edge: (BLACK.alpha(0.40), BLACK.alpha(0.10)),
    primary_highlight: (WHITE.alpha(0.16), WHITE.alpha(0.60)),
    primary_drop: (BLACK.alpha(0.20), BLACK.alpha(0.50)),

    scrim: (BLACK.alpha(0.10), BLACK.alpha(0.40)),
    popup_edge: (BLACK.alpha(0.14), BLACK.alpha(0.60)),
    popup_highlight: (WHITE.alpha(0.0), WHITE.alpha(0.11)),
    item_highlight: (BLACK.alpha(0.04), WHITE.alpha(0.07)),
    item_ring: (BLACK.alpha(0.06), WHITE.alpha(0.06)),
    popup_near: (BLACK.alpha(0.10), BLACK.alpha(0.32)),
    popup_far: (BLACK.alpha(0.08), BLACK.alpha(0.40)),
    tooltip: (Color::srgb(0x17_17_17), Color::srgb(0x37_37_37)),
    on_tooltip: (WHITE, Color::srgb(0xed_ed_ed)),
}

impl Default for Palette {
    fn default() -> Self {
        Self::new(false)
    }
}

impl<C: Clone> Palette<C> {
    /// Set the selected fill, hover fill and contrasting foreground together.
    /// Primary buttons use the hover color at the top of their gradient.
    #[must_use]
    pub fn with_accent(self, fill: C, hover: C, foreground: C) -> Self {
        Self {
            accent: fill,
            accent_hover: hover.clone(),
            primary_top: hover,
            on_accent: foreground,
            ..self
        }
    }

    /// Coordinate keyboard outlines and field borders with the softer field halo.
    #[must_use]
    pub fn with_focus(self, border: C, halo: C) -> Self {
        Self {
            focus: border.clone(),
            field_focus: border,
            field_ring: halo,
            ..self
        }
    }
}
