//! GTK4 / Libadwaita theme tokens, 7 official Adwaita accents + XDG desktop portal dynamic
//! accent color, neutral light/dark surfaces, and Adwaita corner geometry.
//!
//! This is the sole skin for the desktop client. Colors are stored as plain sRGB floats
//! ([`Color`]) so palette math stays exact; they convert to GPUI's `Hsla`/`Rgba` with `.into()`.

use gpui_kit::{Corners, Hsla, Pixels, Rgba};

use crate::models::{AppearanceSettings, ChatAccent, ThemeMode};
use crate::utils::avatar_color_index;

/// An sRGB color with straight alpha, each channel in `0.0..=1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };

    pub const fn from_rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// The same color at `a` alpha.
    pub const fn alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// This color with `on`'s hover/active tint blended over it (GTK hover ~0.07, active ~0.14).
    pub fn state_layer(self, on: Color, opacity: f32) -> Self {
        lerp_color(self, on, opacity)
    }

    pub fn to_rgba(self) -> Rgba {
        Rgba { r: self.r, g: self.g, b: self.b, a: self.a }
    }

    pub fn to_hsla(self) -> Hsla {
        self.to_rgba().into()
    }
}

impl From<Color> for Hsla {
    fn from(c: Color) -> Self {
        c.to_hsla()
    }
}

impl From<Color> for Rgba {
    fn from(c: Color) -> Self {
        c.to_rgba()
    }
}

impl From<Color> for gpui_kit::Fill {
    fn from(c: Color) -> Self {
        gpui_kit::Fill::from(c.to_hsla())
    }
}

/// Per-corner radii in logical pixels (`top_left, top_right, bottom_right, bottom_left`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Radius {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Radius {
    pub const fn all(r: f32) -> Self {
        Self { top_left: r, top_right: r, bottom_right: r, bottom_left: r }
    }

    pub fn to_corners(self) -> Corners<Pixels> {
        Corners {
            top_left: gpui_kit::px(self.top_left),
            top_right: gpui_kit::px(self.top_right),
            bottom_right: gpui_kit::px(self.bottom_right),
            bottom_left: gpui_kit::px(self.bottom_left),
        }
    }
}

impl From<f32> for Radius {
    fn from(r: f32) -> Self {
        Self::all(r)
    }
}

/// Helper to construct an opaque sRGB [`Color`] from `0xRRGGBB`.
pub const fn hex(rgb: u32) -> Color {
    Color {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

/// Color with overridden alpha channel.
pub const fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// Linear interpolation between two colors.
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// Formats a [`Color`] as `#RRGGBB` hex string (for dynamic SVG injection).
pub fn color_to_hex(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Parses `#RRGGBB` or `RRGGBB` into a [`Color`].
pub fn parse_hex_color(s: &str) -> Option<Color> {
    let trimmed = s.trim().trim_start_matches('#');
    if trimmed.len() != 6 {
        return None;
    }
    let val = u32::from_str_radix(trimmed, 16).ok()?;
    Some(hex(val))
}

/// Relative luminance for WCAG contrast checks.
fn luminance(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

/// GTK4 / Libadwaita corner radius scale (`4, 6, 9, 12, 12`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GtkShapes {
    pub extra_small: f32,
    pub small: f32,
    pub medium: f32,
    pub large: f32,
    pub extra_large: f32,
}

pub const ADWAITA_SHAPES: GtkShapes = GtkShapes {
    extra_small: 4.0,
    small: 6.0,
    medium: 9.0,
    large: 12.0,
    extra_large: 12.0,
};

/// Conversation bubble & canvas colors tuned to Libadwaita light/dark surfaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChatColors {
    pub chat_bg: Color,
    pub outgoing: Color,
    pub on_outgoing: Color,
    pub incoming: Color,
    pub on_incoming: Color,
    pub dark: bool,
}

/// Complete GTK4 / Libadwaita surface and semantic token palette passed to widgets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GtkPalette {
    pub dark: bool,
    pub shapes: GtkShapes,

    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,

    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,

    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,

    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,

    pub background: Color,
    pub surface: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,

    /// Mapped to Libadwaita hierarchy:
    /// - `surface_container_lowest`: `@view_bg_color`
    /// - `surface_container_low`: `@card_bg_color` (boxed lists, preference cards)
    /// - `surface_container`: `@sidebar_bg_color` / `@headerbar_bg_color`
    /// - `surface_container_high`: `@popover_bg_color` / flat control surface
    /// - `surface_container_highest`: button/entry/active control surface
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,

    pub chat: ChatColors,
}

#[derive(Debug, Clone, Copy)]
struct AccentSpec {
    swatch: Color,
    light_primary: Color,
    light_on_primary: Color,
    light_primary_container: Color,
    light_on_primary_container: Color,
    light_secondary: Color,
    light_on_secondary: Color,
    light_secondary_container: Color,
    light_on_secondary_container: Color,
    light_outgoing: Color,
    light_on_outgoing: Color,
    light_tinted_bg: Color,
    dark_primary: Color,
    dark_on_primary: Color,
    dark_primary_container: Color,
    dark_on_primary_container: Color,
    dark_secondary: Color,
    dark_on_secondary: Color,
    dark_secondary_container: Color,
    dark_on_secondary_container: Color,
    dark_outgoing: Color,
    dark_on_outgoing: Color,
    dark_tinted_bg: Color,
}

/// Official GNOME / Libadwaita 1.6+ accent palette.
fn accent_spec(accent: ChatAccent) -> AccentSpec {
    match accent {
        // Adwaita Blue (`#3584e4`)
        ChatAccent::Blue => AccentSpec {
            swatch: hex(0x3584E4),
            light_primary: hex(0x3584E4),
            light_on_primary: hex(0xFFFFFF),
            light_primary_container: hex(0xD9E8FB),
            light_on_primary_container: hex(0x133866),
            light_secondary: hex(0x5A6675),
            light_on_secondary: hex(0xFFFFFF),
            light_secondary_container: hex(0xE6EAF0),
            light_on_secondary_container: hex(0x1E2630),
            light_outgoing: hex(0x3584E4),
            light_on_outgoing: hex(0xFFFFFF),
            light_tinted_bg: hex(0xF3F6FB),
            dark_primary: hex(0x78AEED),
            dark_on_primary: hex(0x0F2642),
            dark_primary_container: hex(0x284D7A),
            dark_on_primary_container: hex(0xE6F0FC),
            dark_secondary: hex(0xB6C1D0),
            dark_on_secondary: hex(0x202730),
            dark_secondary_container: hex(0x363A42),
            dark_on_secondary_container: hex(0xEAECEF),
            dark_outgoing: hex(0x3584E4),
            dark_on_outgoing: hex(0xFFFFFF),
            dark_tinted_bg: hex(0x1A212B),
        },
        // Adwaita Amber / Yellow (`#c88800` / `#e5a50a`)
        ChatAccent::Amber => AccentSpec {
            swatch: hex(0xE5A50A),
            light_primary: hex(0xA96F00),
            light_on_primary: hex(0xFFFFFF),
            light_primary_container: hex(0xF9ECC4),
            light_on_primary_container: hex(0x3D2800),
            light_secondary: hex(0x6E6248),
            light_on_secondary: hex(0xFFFFFF),
            light_secondary_container: hex(0xEFEAE0),
            light_on_secondary_container: hex(0x2D2618),
            light_outgoing: hex(0xB87A00),
            light_on_outgoing: hex(0xFFFFFF),
            light_tinted_bg: hex(0xFAF7F0),
            dark_primary: hex(0xF2C14E),
            dark_on_primary: hex(0x2E1E00),
            dark_primary_container: hex(0x5C4312),
            dark_on_primary_container: hex(0xFCF0CE),
            dark_secondary: hex(0xC9BFA8),
            dark_on_secondary: hex(0x282318),
            dark_secondary_container: hex(0x3D3930),
            dark_on_secondary_container: hex(0xF0EBE0),
            dark_outgoing: hex(0xB87A00),
            dark_on_outgoing: hex(0xFFFFFF),
            dark_tinted_bg: hex(0x231F16),
        },
        // Adwaita Red (`#e01b24`)
        ChatAccent::Red => AccentSpec {
            swatch: hex(0xE01B24),
            light_primary: hex(0xC01C28),
            light_on_primary: hex(0xFFFFFF),
            light_primary_container: hex(0xF8DCE0),
            light_on_primary_container: hex(0x4F0C12),
            light_secondary: hex(0x73595B),
            light_on_secondary: hex(0xFFFFFF),
            light_secondary_container: hex(0xEFE6E7),
            light_on_secondary_container: hex(0x2B1D1F),
            light_outgoing: hex(0xC01C28),
            light_on_outgoing: hex(0xFFFFFF),
            light_tinted_bg: hex(0xFAF3F4),
            dark_primary: hex(0xFF7B63),
            dark_on_primary: hex(0x470E07),
            dark_primary_container: hex(0x6E2720),
            dark_on_primary_container: hex(0xFDE4E0),
            dark_secondary: hex(0xD4B9B5),
            dark_on_secondary: hex(0x2E1F1D),
            dark_secondary_container: hex(0x403332),
            dark_on_secondary_container: hex(0xF2E8E7),
            dark_outgoing: hex(0xC01C28),
            dark_on_outgoing: hex(0xFFFFFF),
            dark_tinted_bg: hex(0x261B1C),
        },
        // Adwaita Green (`#2ec27e` / `#3a944a`)
        ChatAccent::Green => AccentSpec {
            swatch: hex(0x2EC27E),
            light_primary: hex(0x268456),
            light_on_primary: hex(0xFFFFFF),
            light_primary_container: hex(0xD4EFE1),
            light_on_primary_container: hex(0x0D3924),
            light_secondary: hex(0x52695D),
            light_on_secondary: hex(0xFFFFFF),
            light_secondary_container: hex(0xE4ECE8),
            light_on_secondary_container: hex(0x1C2922),
            light_outgoing: hex(0x268456),
            light_on_outgoing: hex(0xFFFFFF),
            light_tinted_bg: hex(0xF2F9F5),
            dark_primary: hex(0x6DD39C),
            dark_on_primary: hex(0x0B331F),
            dark_primary_container: hex(0x1E5439),
            dark_on_primary_container: hex(0xDCF5E7),
            dark_secondary: hex(0xAEC8B9),
            dark_on_secondary: hex(0x1C2B23),
            dark_secondary_container: hex(0x303D36),
            dark_on_secondary_container: hex(0xE3EFE8),
            dark_outgoing: hex(0x268456),
            dark_on_outgoing: hex(0xFFFFFF),
            dark_tinted_bg: hex(0x17241E),
        },
        // Adwaita Purple (`#9141ac`)
        ChatAccent::Purple => AccentSpec {
            swatch: hex(0x9141AC),
            light_primary: hex(0x813D9C),
            light_on_primary: hex(0xFFFFFF),
            light_primary_container: hex(0xEEDDF5),
            light_on_primary_container: hex(0x361442),
            light_secondary: hex(0x695970),
            light_on_secondary: hex(0xFFFFFF),
            light_secondary_container: hex(0xECE6F0),
            light_on_secondary_container: hex(0x261D2B),
            light_outgoing: hex(0x813D9C),
            light_on_outgoing: hex(0xFFFFFF),
            light_tinted_bg: hex(0xF7F3FA),
            dark_primary: hex(0xC08AE0),
            dark_on_primary: hex(0x2F123E),
            dark_primary_container: hex(0x552E6B),
            dark_on_primary_container: hex(0xF1E4F7),
            dark_secondary: hex(0xC9BACF),
            dark_on_secondary: hex(0x291E2D),
            dark_secondary_container: hex(0x3D3442),
            dark_on_secondary_container: hex(0xEFE8F2),
            dark_outgoing: hex(0x813D9C),
            dark_on_outgoing: hex(0xFFFFFF),
            dark_tinted_bg: hex(0x211B26),
        },
        // Adwaita Teal (`#2190a4`)
        ChatAccent::Teal => AccentSpec {
            swatch: hex(0x2190A4),
            light_primary: hex(0x1D7E91),
            light_on_primary: hex(0xFFFFFF),
            light_primary_container: hex(0xD4ECF0),
            light_on_primary_container: hex(0x0B363E),
            light_secondary: hex(0x50676B),
            light_on_secondary: hex(0xFFFFFF),
            light_secondary_container: hex(0xE3ECEE),
            light_on_secondary_container: hex(0x1A282B),
            light_outgoing: hex(0x1D7E91),
            light_on_outgoing: hex(0xFFFFFF),
            light_tinted_bg: hex(0xF2F8F9),
            dark_primary: hex(0x63C2D3),
            dark_on_primary: hex(0x083037),
            dark_primary_container: hex(0x1D4F59),
            dark_on_primary_container: hex(0xDCF2F6),
            dark_secondary: hex(0xACC4C9),
            dark_on_secondary: hex(0x1A282B),
            dark_secondary_container: hex(0x2F3C3F),
            dark_on_secondary_container: hex(0xE4EEF0),
            dark_outgoing: hex(0x1D7E91),
            dark_on_outgoing: hex(0xFFFFFF),
            dark_tinted_bg: hex(0x172326),
        },
        // Adwaita Slate (`#6f8396`)
        ChatAccent::Slate => AccentSpec {
            swatch: hex(0x6F8396),
            light_primary: hex(0x53687A),
            light_on_primary: hex(0xFFFFFF),
            light_primary_container: hex(0xDFE6EC),
            light_on_primary_container: hex(0x1D2832),
            light_secondary: hex(0x5B6670),
            light_on_secondary: hex(0xFFFFFF),
            light_secondary_container: hex(0xE7EAEE),
            light_on_secondary_container: hex(0x1F262C),
            light_outgoing: hex(0x53687A),
            light_on_outgoing: hex(0xFFFFFF),
            light_tinted_bg: hex(0xF4F6F8),
            dark_primary: hex(0x9CB2C7),
            dark_on_primary: hex(0x1B2530),
            dark_primary_container: hex(0x374757),
            dark_on_primary_container: hex(0xE4ECF2),
            dark_secondary: hex(0xB8C2CC),
            dark_on_secondary: hex(0x22282E),
            dark_secondary_container: hex(0x363A40),
            dark_on_secondary_container: hex(0xE8ECF0),
            dark_outgoing: hex(0x53687A),
            dark_on_outgoing: hex(0xFFFFFF),
            dark_tinted_bg: hex(0x1C2025),
        },
    }
}

/// Signature swatch color shown for a `ChatAccent` option in Settings & Chat Info.
pub fn accent_swatch_color(accent: ChatAccent) -> Color {
    accent_spec(accent).swatch
}

/// Generates a Libadwaita-tuned `AccentSpec` from an XDG desktop portal `#RRGGBB` accent color.
fn dynamic_accent_spec(seed: Color) -> AccentSpec {
    let white = hex(0xFFFFFF);
    let black = hex(0x000000);
    let light_primary = if luminance(seed) > 0.65 {
        lerp_color(seed, black, 0.35)
    } else {
        seed
    };
    let light_on_primary = if luminance(light_primary) > 0.55 {
        hex(0x1E1E22)
    } else {
        white
    };
    let light_primary_container = lerp_color(white, seed, 0.20);
    let light_on_primary_container = lerp_color(seed, black, 0.65);
    let light_secondary = lerp_color(hex(0x5E5C64), seed, 0.20);
    let light_secondary_container = lerp_color(hex(0xEBEBED), seed, 0.10);
    let light_on_secondary_container = hex(0x241F31);

    let dark_primary = lerp_color(seed, white, 0.42);
    let dark_on_primary = lerp_color(seed, black, 0.72);
    let dark_primary_container = lerp_color(hex(0x2E2E32), seed, 0.38);
    let dark_on_primary_container = lerp_color(seed, white, 0.80);
    let dark_secondary = lerp_color(hex(0xB8B8C2), seed, 0.16);
    let dark_on_secondary = hex(0x1D1D20);
    let dark_secondary_container = lerp_color(hex(0x36363A), seed, 0.15);
    let dark_on_secondary_container = hex(0xF2F2F4);

    let dark_outgoing = lerp_color(seed, black, 0.06);
    let dark_on_outgoing = if luminance(dark_outgoing) > 0.58 {
        hex(0x1D1D20)
    } else {
        white
    };

    AccentSpec {
        swatch: seed,
        light_primary,
        light_on_primary,
        light_primary_container,
        light_on_primary_container,
        light_secondary,
        light_on_secondary: white,
        light_secondary_container,
        light_on_secondary_container,
        light_outgoing: light_primary,
        light_on_outgoing: light_on_primary,
        light_tinted_bg: lerp_color(hex(0xFAFAFA), seed, 0.045),
        dark_primary,
        dark_on_primary,
        dark_primary_container,
        dark_on_primary_container,
        dark_secondary,
        dark_on_secondary,
        dark_secondary_container,
        dark_on_secondary_container,
        dark_outgoing,
        dark_on_outgoing,
        dark_tinted_bg: lerp_color(hex(0x1D1D20), seed, 0.12),
    }
}

/// Resolves dark mode boolean from `ThemeMode` and detected OS dark preference.
pub fn resolve_dark_mode(mode: ThemeMode, system_dark: bool) -> bool {
    match mode {
        ThemeMode::System => system_dark,
        ThemeMode::Light => false,
        ThemeMode::Dark => true,
    }
}

impl GtkPalette {
    /// Builds the GTK4 / Libadwaita palette matching GNOME's neutral surface hierarchy.
    pub fn from_settings(
        appearance: &AppearanceSettings,
        system_dark: bool,
        system_accent_hex: Option<&str>,
        chat_accent_override: Option<ChatAccent>,
    ) -> Self {
        let dark = resolve_dark_mode(appearance.theme_mode, system_dark);
        let dynamic_seed = if appearance.dynamic_color && chat_accent_override.is_none() {
            system_accent_hex.and_then(parse_hex_color)
        } else {
            None
        };
        let active_accent = chat_accent_override.unwrap_or(appearance.accent);
        let spec = match dynamic_seed {
            Some(seed) => dynamic_accent_spec(seed),
            None => accent_spec(active_accent),
        };

        if dark {
            let window_bg = hex(0x222226);
            let view_bg = hex(0x1D1D20);
            Self {
                dark: true,
                shapes: ADWAITA_SHAPES,
                primary: spec.dark_primary,
                on_primary: spec.dark_on_primary,
                primary_container: spec.dark_primary_container,
                on_primary_container: spec.dark_on_primary_container,
                secondary: spec.dark_secondary,
                on_secondary: spec.dark_on_secondary,
                secondary_container: spec.dark_secondary_container,
                on_secondary_container: spec.dark_on_secondary_container,
                tertiary: hex(0x9198A1),
                on_tertiary: hex(0x1D1D20),
                tertiary_container: hex(0x36363A),
                on_tertiary_container: hex(0xE8E8EC),
                error: hex(0xFF7B63),
                on_error: hex(0x3E0E07),
                error_container: hex(0x612722),
                on_error_container: hex(0xFDE4E0),
                background: window_bg,
                surface: window_bg,
                on_surface: hex(0xF2F2F4),
                on_surface_variant: hex(0xA8A8B2),
                outline: hex(0x55555C),
                outline_variant: hex(0x3C3C42),
                surface_container_lowest: view_bg,
                surface_container_low: hex(0x2E2E32),
                surface_container: hex(0x2E2E32),
                surface_container_high: hex(0x36363A),
                surface_container_highest: hex(0x414147),
                chat: ChatColors {
                    chat_bg: if appearance.tinted_background {
                        spec.dark_tinted_bg
                    } else {
                        view_bg
                    },
                    outgoing: spec.dark_outgoing,
                    on_outgoing: spec.dark_on_outgoing,
                    incoming: hex(0x323236),
                    on_incoming: hex(0xF2F2F4),
                    dark: true,
                },
            }
        } else {
            let window_bg = hex(0xFAFAFA);
            let view_bg = hex(0xFFFFFF);
            Self {
                dark: false,
                shapes: ADWAITA_SHAPES,
                primary: spec.light_primary,
                on_primary: spec.light_on_primary,
                primary_container: spec.light_primary_container,
                on_primary_container: spec.light_on_primary_container,
                secondary: spec.light_secondary,
                on_secondary: spec.light_on_secondary,
                secondary_container: spec.light_secondary_container,
                on_secondary_container: spec.light_on_secondary_container,
                tertiary: hex(0x5E5C64),
                on_tertiary: hex(0xFFFFFF),
                tertiary_container: hex(0xEBEBED),
                on_tertiary_container: hex(0x241F31),
                error: hex(0xC01C28),
                on_error: hex(0xFFFFFF),
                error_container: hex(0xF8DCE0),
                on_error_container: hex(0x4F0C12),
                background: window_bg,
                surface: window_bg,
                on_surface: hex(0x241F31),
                on_surface_variant: hex(0x5E5C64),
                outline: hex(0xB8B8BE),
                outline_variant: hex(0xDCDCE0),
                surface_container_lowest: view_bg,
                surface_container_low: view_bg,
                surface_container: hex(0xEBEBED),
                surface_container_high: hex(0xF0F0F2),
                surface_container_highest: hex(0xE4E4E8),
                chat: ChatColors {
                    chat_bg: if appearance.tinted_background {
                        spec.light_tinted_bg
                    } else {
                        window_bg
                    },
                    outgoing: spec.light_outgoing,
                    on_outgoing: spec.light_on_outgoing,
                    incoming: hex(0xEBEBED),
                    on_incoming: hex(0x241F31),
                    dark: false,
                },
            }
        }
    }

    /// Applies live system GTK CSS colors (`window_bg_color`, `view_bg_color`, `headerbar_bg_color`,
    /// `card_bg_color`, `popover_bg_color`, `borders`, `error_bg_color`, and `accent_bg_color` /
    /// `accent_fg_color` when `dynamic_color` is enabled).
    ///
    /// Surface overrides apply automatically when `ThemeMode::System` is active, or when the
    /// user's explicit Light/Dark mode matches the GTK theme's polarity.
    pub fn apply_system_gtk(
        mut self,
        gtk: &crate::backend::gtk_settings::SystemGtkSettings,
        appearance: &AppearanceSettings,
        chat_accent_override: Option<ChatAccent>,
    ) -> Self {
        let polarity_matches = appearance.theme_mode == ThemeMode::System
            || gtk.prefer_dark.is_none()
            || gtk.prefer_dark == Some(self.dark);

        if polarity_matches {
            if let Some(bg) = gtk.window_bg_color.as_deref().and_then(parse_hex_color) {
                self.background = bg;
                self.surface = bg;
            }
            if let Some(fg) = gtk.window_fg_color.as_deref().and_then(parse_hex_color) {
                self.on_surface = fg;
            }
            let view_bg = gtk
                .view_bg_color
                .as_deref()
                .and_then(parse_hex_color)
                .unwrap_or(self.surface_container_lowest);
            self.surface_container_lowest = view_bg;

            let header_bg = gtk
                .headerbar_bg_color
                .as_deref()
                .and_then(parse_hex_color)
                .unwrap_or_else(|| lerp_color(self.surface, self.on_surface, if self.dark { 0.05 } else { 0.035 }));
            self.surface_container = header_bg;

            let card_bg = gtk
                .card_bg_color
                .as_deref()
                .and_then(parse_hex_color)
                .unwrap_or(view_bg);
            self.surface_container_low = card_bg;

            let popover_bg = gtk
                .popover_bg_color
                .as_deref()
                .and_then(parse_hex_color)
                .unwrap_or_else(|| lerp_color(card_bg, self.on_surface, if self.dark { 0.04 } else { 0.02 }));
            self.surface_container_high = popover_bg;
            self.surface_container_highest = lerp_color(
                popover_bg,
                self.on_surface,
                if self.dark { 0.09 } else { 0.06 },
            );

            if let Some(border) = gtk.border_color.as_deref().and_then(parse_hex_color) {
                self.outline_variant = border;
                self.outline = lerp_color(border, self.on_surface, 0.25);
            } else if gtk.has_surface_colors() {
                self.outline_variant = lerp_color(self.surface, self.on_surface, 0.14);
                self.outline = lerp_color(self.surface, self.on_surface, 0.30);
            }

            if gtk.has_surface_colors() {
                self.on_surface_variant = lerp_color(self.surface, self.on_surface, 0.68);
                let incoming_fg = gtk
                    .view_fg_color
                    .as_deref()
                    .and_then(parse_hex_color)
                    .unwrap_or(self.on_surface);
                self.chat.incoming = lerp_color(view_bg, incoming_fg, if self.dark { 0.12 } else { 0.08 });
                self.chat.on_incoming = incoming_fg;
                self.chat.chat_bg = if appearance.tinted_background {
                    lerp_color(view_bg, self.primary, if self.dark { 0.12 } else { 0.08 })
                } else {
                    view_bg
                };
            }

            if let Some(err) = gtk.error_bg_color.as_deref().and_then(parse_hex_color) {
                self.error = err;
                self.error_container = lerp_color(self.surface, err, if self.dark { 0.24 } else { 0.14 });
                self.on_error_container = lerp_color(err, self.on_surface, 0.35);
            }
        }

        if appearance.dynamic_color && chat_accent_override.is_none() {
            if let Some(acc) = gtk.accent_color.as_deref().and_then(parse_hex_color) {
                let spec = dynamic_accent_spec(acc);
                if self.dark {
                    self.primary = spec.dark_primary;
                    self.on_primary = gtk
                        .accent_fg_color
                        .as_deref()
                        .and_then(parse_hex_color)
                        .unwrap_or(spec.dark_on_primary);
                    self.primary_container = spec.dark_primary_container;
                    self.on_primary_container = spec.dark_on_primary_container;
                    self.secondary = spec.dark_secondary;
                    self.on_secondary = spec.dark_on_secondary;
                    self.secondary_container = spec.dark_secondary_container;
                    self.on_secondary_container = spec.dark_on_secondary_container;
                    self.chat.outgoing = spec.dark_outgoing;
                    self.chat.on_outgoing = gtk
                        .accent_fg_color
                        .as_deref()
                        .and_then(parse_hex_color)
                        .unwrap_or(spec.dark_on_outgoing);
                } else {
                    self.primary = spec.light_primary;
                    self.on_primary = gtk
                        .accent_fg_color
                        .as_deref()
                        .and_then(parse_hex_color)
                        .unwrap_or(spec.light_on_primary);
                    self.primary_container = spec.light_primary_container;
                    self.on_primary_container = spec.light_on_primary_container;
                    self.secondary = spec.light_secondary;
                    self.on_secondary = spec.light_on_secondary;
                    self.secondary_container = spec.light_secondary_container;
                    self.on_secondary_container = spec.light_on_secondary_container;
                    self.chat.outgoing = spec.light_outgoing;
                    self.chat.on_outgoing = gtk
                        .accent_fg_color
                        .as_deref()
                        .and_then(parse_hex_color)
                        .unwrap_or(spec.light_on_outgoing);
                }
                if appearance.tinted_background {
                    let base = if self.dark {
                        self.surface_container_lowest
                    } else {
                        self.background
                    };
                    self.chat.chat_bg = lerp_color(base, self.primary, if self.dark { 0.12 } else { 0.08 });
                }
            }
        }
        self
    }

    /// What a fill keeps of itself once the window is fully see-through (borrowed from Sonora).
    pub const SURFACE_FLOOR: f32 = 0.20;
    pub const HEADER_FLOOR: f32 = 0.15;
    pub const EDGE_FLOOR: f32 = 0.20;
    pub const SURFACE_WEIGHT: f32 = 0.68;
    pub const HEADER_WEIGHT: f32 = 0.50;
    pub const CLEAR_RAMP: f32 = 0.10;

    /// How far the cuts have set in on a window that keeps `opacity` of itself (from Sonora).
    pub fn clearing(opacity: f32) -> f32 {
        ((1.0 - opacity) / Self::CLEAR_RAMP).clamp(0.0, 1.0)
    }

    /// Thins one fill for a window that keeps `opacity` of itself, leaving `floor` of the fill
    /// behind when the window keeps nothing (from Sonora's `veil`).
    pub fn veil(color: Color, opacity: f32, floor: f32) -> Color {
        Color {
            a: color.a * (opacity + (1.0 - opacity) * floor),
            ..color
        }
    }

    /// Applies background-only window transparency (`0.40..=1.0`) using Sonora's layered veiling.
    ///
    /// Base window & pane backgrounds take `veil(c, opacity, 0.0)` so at full clearing the desktop
    /// shines through without any muddy tint. Headers, cards, and borders use Sonora's weighted
    /// floors so inner controls stay legible and never collapse into muddy gray.
    pub fn with_window_opacity(mut self, opacity: f32) -> Self {
        if opacity >= 0.999 {
            return self;
        }
        let a = opacity.clamp(0.40, 1.0);
        let clear = Self::clearing(a);
        let weight = |full: f32| 1.0 - (1.0 - full) * clear;

        // Base desktop see-through backdrops (0 floor at full clearing, exactly like Sonora)
        self.background = Self::veil(self.background, a, 0.0);
        self.surface = Self::veil(self.surface, a, 0.0);
        self.chat.chat_bg = Self::veil(self.chat.chat_bg, a, 0.0);

        // Header bars & chrome
        let bar_veil = Self::veil(self.surface_container, a, Self::HEADER_FLOOR);
        self.surface_container = bar_veil.alpha((bar_veil.a * weight(Self::HEADER_WEIGHT)).clamp(0.0, 1.0));

        // Inner cards & boxed preference rows sitting over a pane backdrop
        let card_veil = Self::veil(self.surface_container_low, a, Self::SURFACE_FLOOR);
        let card_a = (card_veil.a * weight(Self::SURFACE_WEIGHT)).clamp(0.0, 1.0);
        self.surface_container_low = card_veil.alpha(card_a);
        self.surface_container_lowest = Self::veil(self.surface_container_lowest, a, Self::SURFACE_FLOOR).alpha(card_a);

        // Subtle border cut
        self.outline_variant = Self::veil(self.outline_variant, a, Self::EDGE_FLOOR);
        self
    }

    /// Returns a copy of this palette with per-chat accent override applied for the chat pane.
    pub fn with_chat_accent(
        &self,
        appearance: &AppearanceSettings,
        system_dark: bool,
        system_accent_hex: Option<&str>,
        override_accent: Option<ChatAccent>,
    ) -> Self {
        match override_accent {
            Some(acc) => Self::from_settings(appearance, system_dark, system_accent_hex, Some(acc)),
            None => *self,
        }
    }
}

/// Letter avatar container & content colors (12 Adwaita-harmonized pastel/tinted pairs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvatarColors {
    pub container: Color,
    pub content: Color,
}

pub const AVATAR_PALETTE: [AvatarColors; 12] = [
    AvatarColors { container: hex(0xD6E6FB), content: hex(0x1C5FB8) }, // blue
    AvatarColors { container: hex(0xD4ECF4), content: hex(0x126B8A) }, // cyan
    AvatarColors { container: hex(0xD2EFEA), content: hex(0x166F63) }, // teal
    AvatarColors { container: hex(0xD5F0DF), content: hex(0x227848) }, // green
    AvatarColors { container: hex(0xEAEFD2), content: hex(0x5E6B1C) }, // lime
    AvatarColors { container: hex(0xFBF0CC), content: hex(0x8C6300) }, // amber
    AvatarColors { container: hex(0xFBE1CE), content: hex(0xA64B14) }, // orange
    AvatarColors { container: hex(0xF9D7DB), content: hex(0xA81D2B) }, // red
    AvatarColors { container: hex(0xF7D9EB), content: hex(0x9E266B) }, // pink
    AvatarColors { container: hex(0xEADBF5), content: hex(0x6D3494) }, // purple
    AvatarColors { container: hex(0xE1E2F8), content: hex(0x4348A8) }, // indigo
    AvatarColors { container: hex(0xE0E4E8), content: hex(0x4A5968) }, // slate
];

/// Deterministic avatar colors for `key`.
pub fn avatar_colors(key: &str) -> AvatarColors {
    AVATAR_PALETTE[avatar_color_index(key, AVATAR_PALETTE.len())]
}

/// Theme-aware avatar colors: crisp pastels in light mode, muted deep tint + light glyph in dark.
pub fn avatar_colors_for_theme(key: &str, dark: bool) -> AvatarColors {
    let c = avatar_colors(key);
    if dark {
        AvatarColors {
            container: lerp_color(hex(0x2C2C30), c.content, 0.45),
            content: c.container,
        }
    } else {
        c
    }
}

/// Group member name color on incoming bubbles, readable in both light & dark modes.
pub fn sender_name_color(key: &str, dark: bool) -> Color {
    let c = avatar_colors(key);
    if dark {
        c.container
    } else {
        c.content
    }
}

// ============================================================================
// Shape and surface helpers shared by the widgets
// ============================================================================

/// Corner radius helper for Libadwaita `.boxed-list` preference groups (`12px` outer / `0px` inner).
pub fn adwaita_group_radius(index: usize, count: usize) -> Radius {
    if count <= 1 {
        Radius::from(12.0)
    } else if index == 0 {
        Radius {
            top_left: 12.0,
            top_right: 12.0,
            bottom_right: 0.0,
            bottom_left: 0.0,
        }
    } else if index + 1 == count {
        Radius {
            top_left: 0.0,
            top_right: 0.0,
            bottom_right: 12.0,
            bottom_left: 12.0,
        }
    } else {
        Radius::from(0.0)
    }
}

/// Grouped chat bubble radius (`12px` outer / `4px` inner tail corners).
pub fn grouped_bubble_radius(is_self: bool, first_of_run: bool, last_of_run: bool) -> Radius {
    let big = 12.0;
    let small = 4.0;
    if is_self {
        Radius {
            top_left: big,
            bottom_left: big,
            top_right: if first_of_run { big } else { small },
            bottom_right: if last_of_run { big } else { small },
        }
    } else {
        Radius {
            top_right: big,
            bottom_right: big,
            top_left: if first_of_run { big } else { small },
            bottom_left: if last_of_run { big } else { small },
        }
    }
}

/// Adwaita toast surface (`AdwToast`).
pub fn inverse_surface(p: &GtkPalette) -> Color {
    if p.dark {
        hex(0x3D3D42)
    } else {
        hex(0x2B2B30)
    }
}

/// Adwaita toast text color.
pub fn inverse_on_surface(_p: &GtkPalette) -> Color {
    hex(0xFFFFFF)
}

/// Adwaita dialog backdrop scrim.
pub const SCRIM: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.36);

/// Subtle GTK4 / Libadwaita elevation shadows for popovers, menus, and dialogs.
pub fn elevation_shadow(p: &GtkPalette, level: u8) -> Vec<gpui_kit::BoxShadow> {
    let (y, blur, alpha) = match level {
        0 => return Vec::new(),
        1 => (1.0, 3.0, if p.dark { 0.32 } else { 0.08 }),
        2 => (2.0, 8.0, if p.dark { 0.38 } else { 0.12 }),
        3 => (4.0, 16.0, if p.dark { 0.46 } else { 0.16 }),
        _ => (6.0, 24.0, if p.dark { 0.52 } else { 0.20 }),
    };
    vec![gpui_kit::BoxShadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, alpha).into(),
        offset: gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(y)),
        blur_radius: gpui_kit::px(blur),
        spread_radius: gpui_kit::px(0.0),
        inset: false,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_seven_adwaita_accents_resolve_in_light_and_dark() {
        for accent in ChatAccent::ALL {
            let mut app = AppearanceSettings::default();
            app.accent = accent;
            app.theme_mode = ThemeMode::Light;
            let light = GtkPalette::from_settings(&app, false, None, None);
            assert!(!light.dark);
            assert_eq!(light.background, hex(0xFAFAFA));
            assert_eq!(light.shapes, ADWAITA_SHAPES);

            app.theme_mode = ThemeMode::Dark;
            let dark = GtkPalette::from_settings(&app, false, None, None);
            assert!(dark.dark);
            assert_eq!(dark.background, hex(0x222226));
            assert_eq!(dark.shapes, ADWAITA_SHAPES);
        }
    }

    #[test]
    fn dynamic_desktop_accent_generates_custom_palette() {
        let app = AppearanceSettings {
            theme_mode: ThemeMode::Light,
            dynamic_color: true,
            ..Default::default()
        };
        let p = GtkPalette::from_settings(&app, false, Some("#3584E4"), None);
        assert_eq!(p.primary, hex(0x3584E4));
        assert_ne!(p.primary_container, hex(0xFFFFFF));
    }

    #[test]
    fn adwaita_group_and_bubble_radii() {
        assert_eq!(adwaita_group_radius(0, 1), Radius::from(12.0));
        let top = adwaita_group_radius(0, 3);
        assert_eq!(top.top_left, 12.0);
        assert_eq!(top.bottom_left, 0.0);
        let mid = adwaita_group_radius(1, 3);
        assert_eq!(mid, Radius::from(0.0));
        let bubble = grouped_bubble_radius(true, false, false);
        assert_eq!(bubble.top_left, 12.0);
        assert_eq!(bubble.top_right, 4.0);
        assert_eq!(bubble.bottom_right, 4.0);
    }

    #[test]
    fn window_opacity_only_affects_backgrounds() {
        let base = GtkPalette::from_settings(&AppearanceSettings::default(), true, None, None);
        let t = base.with_window_opacity(0.65);
        assert!((t.background.a - 0.65).abs() < 0.001);
        assert!((t.chat.chat_bg.a - 0.65).abs() < 0.001);
        assert!((t.surface_container.a - 0.65).abs() < 0.001);
        assert_eq!(t.on_surface.a, 1.0);
        assert_eq!(t.chat.on_incoming.a, 1.0);
        assert_eq!(t.chat.incoming.a, 1.0);
        assert_eq!(t.surface_container_high.a, 1.0);
    }
}
