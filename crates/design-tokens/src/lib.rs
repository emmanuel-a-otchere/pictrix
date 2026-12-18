//! Design token definitions and resolution for Pictrix.
//!
//! This crate provides a three-tier token system:
//! - **Primitive tokens**: Raw values (colors, spacing, radii, etc.)
//! - **Semantic tokens**: Purpose-driven mappings (surface.panel, text.primary, etc.)
//! - **Platform tokens**: Per-OS overrides (provided by design-tokens-android/ios)
//!
//! Tokens are defined in JSON files and code-generated to Rust constants at build time.

/// A color value that can be either a fixed RGB/RGBA or a themed value
/// that resolves differently in light and dark modes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColorValue {
    /// Fixed RGB color (0-255 per channel).
    Rgb(u8, u8, u8),
    /// Fixed RGBA color (0-255 per channel, 0.0-1.0 alpha).
    Rgba(u8, u8, u8, f32),
    /// Themed color with separate light and dark resolved values.
    Themed {
        light: ResolvedColor,
        dark: ResolvedColor,
    },
}

impl ColorValue {
    /// Resolve this color value for the given color mode.
    pub fn resolve(&self, mode: ColorMode) -> ResolvedColor {
        match self {
            Self::Rgb(r, g, b) => ResolvedColor::Rgb(*r, *g, *b),
            Self::Rgba(r, g, b, a) => ResolvedColor::Rgba(*r, *g, *b, *a),
            Self::Themed { light, dark } => match mode {
                ColorMode::Light => *light,
                ColorMode::Dark => *dark,
            },
        }
    }

    /// Create a themed color from two resolved color values.
    pub const fn themed(light: ResolvedColor, dark: ResolvedColor) -> Self {
        Self::Themed { light, dark }
    }
}

/// A fully resolved color value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResolvedColor {
    Rgb(u8, u8, u8),
    Rgba(u8, u8, u8, f32),
}

impl ResolvedColor {
    /// Convert to an RGBA8 tuple (r, g, b, a) where each component is 0-255.
    pub fn to_rgba8(&self) -> (u8, u8, u8, u8) {
        match self {
            Self::Rgb(r, g, b) => (*r, *g, *b, 255),
            Self::Rgba(r, g, b, a) => (*r, *g, *b, (a * 255.0) as u8),
        }
    }

    /// Get the red channel.
    pub fn r(&self) -> u8 {
        match self {
            Self::Rgb(r, _, _) => *r,
            Self::Rgba(r, _, _, _) => *r,
        }
    }

    /// Get the green channel.
    pub fn g(&self) -> u8 {
        match self {
            Self::Rgb(_, g, _) => *g,
            Self::Rgba(_, g, _, _) => *g,
        }
    }

    /// Get the blue channel.
    pub fn b(&self) -> u8 {
        match self {
            Self::Rgb(_, _, b) => *b,
            Self::Rgba(_, _, b, _) => *b,
        }
    }

    /// Get the alpha channel (0-255).
    pub fn a(&self) -> u8 {
        match self {
            Self::Rgb(_, _, _) => 255,
            Self::Rgba(_, _, _, a) => (*a * 255.0) as u8,
        }
    }
}

/// Color mode (light or dark).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColorMode {
    Light,
    Dark,
}

impl ColorMode {
    /// Determine color mode from a theme definition.
    pub fn from_theme(theme: &ThemeDefinition) -> Self {
        if theme.is_dark {
            Self::Dark
        } else {
            Self::Light
        }
    }
}

/// A color palette for a theme.
#[derive(Clone, Debug)]
pub struct Palette {
    pub accent: ColorValue,
    pub accent_bright: ColorValue,
    pub background: ColorValue,
    pub panel: ColorValue,
    pub card: ColorValue,
    pub border: ColorValue,
    pub text_primary: ColorValue,
    pub text_secondary: ColorValue,
}

/// A theme definition.
#[derive(Clone, Debug)]
pub struct ThemeDefinition {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub is_dark: bool,
    pub palette: Palette,
}

/// Platform-specific metrics that override shared defaults.
#[derive(Clone, Debug)]
pub struct PlatformMetrics {
    /// Standard control height (buttons, inputs, etc.)
    pub control_height: f32,
    /// Minimum touch target size.
    pub touch_target: f32,
    /// Toolbar/header height.
    pub toolbar_height: f32,
    /// Card corner radius.
    pub card_radius: f32,
    /// Bottom sheet corner radius.
    pub bottom_sheet_radius: f32,
    /// Floating action button margin from screen edge.
    pub fab_margin: f32,
    /// Tab bar height (iOS) or bottom nav height (Android).
    pub tab_bar_height: f32,
    /// Whether ripple effect is enabled.
    pub ripple_enabled: bool,
    /// Whether haptic feedback is enabled.
    pub haptic_enabled: bool,
    /// Content margin for screens.
    pub content_margin: f32,
    /// Spacing between cards.
    pub card_gap: f32,
}

impl Default for PlatformMetrics {
    fn default() -> Self {
        Self {
            control_height: 40.0,
            touch_target: 48.0,
            toolbar_height: 56.0,
            card_radius: 12.0,
            bottom_sheet_radius: 16.0,
            fab_margin: 16.0,
            tab_bar_height: 56.0,
            ripple_enabled: true,
            haptic_enabled: true,
            content_margin: 16.0,
            card_gap: 8.0,
        }
    }
}

/// Trait for platform-specific token providers.
pub trait TokenProvider: Send + Sync {
    /// Resolve a semantic color token for the given mode.
    fn resolve_color(&self, token: &ColorValue, mode: ColorMode) -> ResolvedColor;

    /// Get platform-specific metrics.
    fn metrics(&self) -> &PlatformMetrics;

    /// Get the current theme.
    fn theme(&self) -> &ThemeDefinition;

    /// Set the current theme.
    fn set_theme(&mut self, theme: ThemeDefinition);

    /// Get the current color mode.
    fn color_mode(&self) -> ColorMode {
        ColorMode::from_theme(self.theme())
    }
}

/// Shared token provider that reads from the generated token constants.
pub struct SharedTokenProvider {
    metrics: PlatformMetrics,
    theme: ThemeDefinition,
}

impl SharedTokenProvider {
    pub fn new(theme: ThemeDefinition) -> Self {
        Self {
            metrics: PlatformMetrics::default(),
            theme,
        }
    }

    pub fn with_metrics(mut self, metrics: PlatformMetrics) -> Self {
        self.metrics = metrics;
        self
    }
}

impl TokenProvider for SharedTokenProvider {
    fn resolve_color(&self, token: &ColorValue, mode: ColorMode) -> ResolvedColor {
        token.resolve(mode)
    }

    fn metrics(&self) -> &PlatformMetrics {
        &self.metrics
    }

    fn theme(&self) -> &ThemeDefinition {
        &self.theme
    }

    fn set_theme(&mut self, theme: ThemeDefinition) {
        self.theme = theme;
    }
}

// Generated token modules
pub mod primitive {
    include!(concat!(env!("OUT_DIR"), "/primitive_tokens.rs"));
}

pub mod semantic {
    include!(concat!(env!("OUT_DIR"), "/semantic_tokens.rs"));
}

pub mod themes {
    use super::{ColorValue, Palette, ThemeDefinition};
    include!(concat!(env!("OUT_DIR"), "/theme_tokens.rs"));
}

// Re-export commonly used items
pub use primitive::*;
pub use semantic::*;
pub use themes::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_resolution() {
        let color = ColorValue::Rgb(68, 119, 171);
        let resolved = color.resolve(ColorMode::Dark);
        assert_eq!(resolved.to_rgba8(), (68, 119, 171, 255));
    }

    #[test]
    fn test_themed_color() {
        let themed = ColorValue::Themed {
            light: ResolvedColor::Rgb(255, 255, 255),
            dark: ResolvedColor::Rgb(10, 12, 16),
        };

        let light_resolved = themed.resolve(ColorMode::Light);
        assert_eq!(light_resolved.to_rgba8(), (255, 255, 255, 255));

        let dark_resolved = themed.resolve(ColorMode::Dark);
        assert_eq!(dark_resolved.to_rgba8(), (10, 12, 16, 255));
    }

    #[test]
    fn test_rgba_resolution() {
        let color = ColorValue::Rgba(68, 119, 171, 0.5);
        let resolved = color.resolve(ColorMode::Dark);
        let (r, g, b, a) = resolved.to_rgba8();
        assert_eq!((r, g, b), (68, 119, 171));
        assert!((a as i16 - 127).abs() <= 1);
    }

    #[test]
    fn test_default_metrics() {
        let metrics = PlatformMetrics::default();
        assert_eq!(metrics.control_height, 40.0);
        assert_eq!(metrics.touch_target, 48.0);
        assert!(metrics.ripple_enabled);
    }

    #[test]
    fn test_shared_provider() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        assert_eq!(provider.theme().id, "plain-grey-dark");
        assert_eq!(provider.color_mode(), ColorMode::Dark);
    }

    #[test]
    fn test_primitive_colors_exist() {
        let blue = primitive::color::blue::_500;
        assert_eq!(blue, (68, 119, 171));
    }

    #[test]
    fn test_semantic_tokens_exist() {
        let _ = semantic::surface::BACKGROUND;
        let _ = semantic::text::PRIMARY;
        let _ = semantic::accent::DEFAULT;
    }

    #[test]
    fn test_themes_exist() {
        assert_eq!(themes::ALL.len(), 6);
        assert!(themes::ALL.iter().any(|t| t.id == "obsidian-blue"));
        assert!(themes::ALL.iter().any(|t| t.id == "plain-grey-dark"));
    }
}
