//! Android platform token overrides for Pictrix.
//!
//! Provides Android-specific metric overrides following Material Design guidelines:
//! - Control height: 40dp (vs 44pt on iOS)
//! - Touch target: 48dp minimum
//! - Toolbar height: 56dp
//! - Ripple effect enabled
//! - Bottom sheet presentation

use design_tokens::{
    ColorMode, ColorValue, PlatformMetrics, ResolvedColor, SharedTokenProvider, ThemeDefinition,
    TokenProvider,
};

/// Android-specific platform metrics following Material Design 3 guidelines.
pub const ANDROID_METRICS: PlatformMetrics = PlatformMetrics {
    control_height: 40.0,      // Material: 40dp standard control
    touch_target: 48.0,        // Material: 48dp minimum touch target
    toolbar_height: 56.0,      // Material: 56dp app bar
    card_radius: 12.0,         // Material 3: 12dp card radius
    bottom_sheet_radius: 16.0, // Material 3: 16dp bottom sheet
    fab_margin: 16.0,          // Material: 16dp FAB margin
    tab_bar_height: 56.0,      // Material: 56dp bottom nav
    ripple_enabled: true,      // Android has ripple effect
    haptic_enabled: true,      // Android haptic feedback
    content_margin: 16.0,      // Material: 16dp content margin
    card_gap: 0.0,             // Material 3: edge-to-edge cards on mobile
};

/// Android token provider that wraps the shared provider with Android-specific overrides.
pub struct AndroidTokenProvider {
    inner: SharedTokenProvider,
}

impl AndroidTokenProvider {
    /// Create a new Android token provider with the given theme.
    pub fn new(theme: ThemeDefinition) -> Self {
        Self {
            inner: SharedTokenProvider::new(theme).with_metrics(ANDROID_METRICS),
        }
    }

    /// Create with the default theme (Plain Grey Dark).
    pub fn default_theme() -> Self {
        Self::new(design_tokens::themes::PLAIN_GREY_DARK.clone())
    }
}

impl TokenProvider for AndroidTokenProvider {
    fn resolve_color(&self, token: &ColorValue, mode: ColorMode) -> ResolvedColor {
        // Android uses the shared resolution for now.
        // Platform-specific color overrides can be added here.
        self.inner.resolve_color(token, mode)
    }

    fn metrics(&self) -> &PlatformMetrics {
        self.inner.metrics()
    }

    fn theme(&self) -> &ThemeDefinition {
        self.inner.theme()
    }

    fn set_theme(&mut self, theme: ThemeDefinition) {
        self.inner.set_theme(theme);
    }
}

#[cfg(test)]
#[allow(clippy::assertions_on_constants)]
mod tests {
    use super::*;

    #[test]
    fn test_android_metrics() {
        assert_eq!(ANDROID_METRICS.control_height, 40.0);
        assert_eq!(ANDROID_METRICS.touch_target, 48.0);
        assert_eq!(ANDROID_METRICS.toolbar_height, 56.0);
        assert!(ANDROID_METRICS.ripple_enabled);
    }

    #[test]
    fn test_android_provider() {
        let provider = AndroidTokenProvider::default_theme();
        assert_eq!(provider.metrics().control_height, 40.0);
        assert_eq!(provider.metrics().touch_target, 48.0);
        assert!(provider.metrics().ripple_enabled);
    }

    #[test]
    fn test_android_color_resolution() {
        let provider = AndroidTokenProvider::default_theme();
        let color = ColorValue::Rgb(68, 119, 171);
        let resolved = provider.resolve_color(&color, ColorMode::Dark);
        assert_eq!(resolved.to_rgba8(), (68, 119, 171, 255));
    }
}
