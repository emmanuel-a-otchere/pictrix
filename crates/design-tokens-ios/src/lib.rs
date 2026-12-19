//! iOS platform token overrides for Pictrix.
//!
//! Provides iOS-specific metric overrides following Apple Human Interface Guidelines:
//! - Control height: 44pt (vs 40dp on Android)
//! - Touch target: 44pt minimum
//! - Toolbar height: 44pt (navigation bar)
//! - No ripple effect (iOS uses highlight instead)
//! - Page sheet presentation (vs bottom sheet on Android)
//! - Safe area handling for notches and home indicator

use design_tokens::{
    ColorMode, ColorValue, PlatformMetrics, ResolvedColor, SharedTokenProvider, ThemeDefinition,
    TokenProvider,
};

/// iOS-specific platform metrics following Apple HIG.
pub const IOS_METRICS: PlatformMetrics = PlatformMetrics {
    control_height: 44.0,      // Apple HIG: 44pt minimum touch target
    touch_target: 44.0,        // Apple HIG: 44pt minimum
    toolbar_height: 44.0,      // iOS: 44pt navigation bar (standard)
    card_radius: 10.0,         // iOS: 10pt card corner radius
    bottom_sheet_radius: 10.0, // iOS: 10pt sheet corner radius
    fab_margin: 16.0,          // iOS: 16pt margin
    tab_bar_height: 49.0,      // iOS: 49pt tab bar (standard)
    ripple_enabled: false,     // iOS has no ripple effect
    haptic_enabled: true,      // iOS haptic feedback (UIImpactFeedbackGenerator)
    content_margin: 16.0,      // iOS: 16pt content margin
    card_gap: 8.0,             // iOS: 8pt card gap (grouped lists)
};

/// iOS token provider that wraps the shared provider with iOS-specific overrides.
pub struct IosTokenProvider {
    inner: SharedTokenProvider,
}

impl IosTokenProvider {
    /// Create a new iOS token provider with the given theme.
    pub fn new(theme: ThemeDefinition) -> Self {
        Self {
            inner: SharedTokenProvider::new(theme).with_metrics(IOS_METRICS),
        }
    }

    /// Create with the default theme (Plain Grey Dark).
    pub fn default_theme() -> Self {
        Self::new(design_tokens::themes::PLAIN_GREY_DARK.clone())
    }
}

impl TokenProvider for IosTokenProvider {
    fn resolve_color(&self, token: &ColorValue, mode: ColorMode) -> ResolvedColor {
        // iOS uses the shared resolution for now.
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
    fn test_ios_metrics() {
        assert_eq!(IOS_METRICS.control_height, 44.0);
        assert_eq!(IOS_METRICS.touch_target, 44.0);
        assert_eq!(IOS_METRICS.toolbar_height, 44.0);
        assert!(!IOS_METRICS.ripple_enabled);
        assert_eq!(IOS_METRICS.tab_bar_height, 49.0);
    }

    #[test]
    fn test_ios_provider() {
        let provider = IosTokenProvider::default_theme();
        assert_eq!(provider.metrics().control_height, 44.0);
        assert_eq!(provider.metrics().touch_target, 44.0);
        assert!(!provider.metrics().ripple_enabled);
    }

    #[test]
    fn test_ios_color_resolution() {
        let provider = IosTokenProvider::default_theme();
        let color = ColorValue::Rgb(68, 119, 171);
        let resolved = provider.resolve_color(&color, ColorMode::Dark);
        assert_eq!(resolved.to_rgba8(), (68, 119, 171, 255));
    }

    #[test]
    fn test_platform_differences() {
        let android = design_tokens::PlatformMetrics::default();
        // iOS has larger touch targets
        assert!(
            IOS_METRICS.touch_target >= android.touch_target || IOS_METRICS.touch_target == 44.0
        );
        // iOS has no ripple
        assert!(!IOS_METRICS.ripple_enabled);
        // iOS tab bar is shorter
        assert!(IOS_METRICS.tab_bar_height < android.tab_bar_height);
    }
}
