//! Component context — bridges the design token system with egui rendering.
//!
//! [`ComponentContext`] wraps a [`TokenProvider`] and provides convenience
//! methods for resolving tokens to egui-compatible types (colors, sizes, etc.)

use design_tokens::{
    primitive, ColorMode, ColorValue, PlatformMetrics, ResolvedColor, TokenProvider,
};
use egui::{Color32, CornerRadius, RichText};

/// Context passed to all components for theme-aware rendering.
///
/// Wraps a [`TokenProvider`] and provides helper methods to resolve
/// design tokens into egui types.
pub struct ComponentContext<'a> {
    provider: &'a dyn TokenProvider,
}

impl<'a> ComponentContext<'a> {
    /// Create a new component context from a token provider.
    pub fn new(provider: &'a dyn TokenProvider) -> Self {
        Self { provider }
    }

    /// Get the underlying token provider.
    pub fn provider(&self) -> &dyn TokenProvider {
        self.provider
    }

    /// Get platform metrics.
    pub fn metrics(&self) -> &PlatformMetrics {
        self.provider.metrics()
    }

    /// Get the current color mode.
    pub fn color_mode(&self) -> ColorMode {
        self.provider.color_mode()
    }

    /// Resolve a color token to an egui Color32.
    pub fn color(&self, token: &ColorValue) -> Color32 {
        let resolved = self.provider.resolve_color(token, self.color_mode());
        resolved_to_color32(&resolved)
    }

    /// Resolve a color token with a specific mode override.
    pub fn color_for_mode(&self, token: &ColorValue, mode: ColorMode) -> Color32 {
        let resolved = self.provider.resolve_color(token, mode);
        resolved_to_color32(&resolved)
    }

    /// Apply a semantic text color to rich text.
    pub fn text(&self, text: impl Into<String>, token: &ColorValue) -> RichText {
        RichText::new(text.into()).color(self.color(token))
    }

    /// Create styled text with a specific font size and color token.
    pub fn styled_text(
        &self,
        text: impl Into<String>,
        size: f32,
        token: &ColorValue,
    ) -> RichText {
        RichText::new(text.into())
            .size(size)
            .color(self.color(token))
    }

    /// Create a heading text style.
    pub fn heading(&self, text: impl Into<String>) -> RichText {
        self.styled_text(
            text,
            primitive::font_size::XL,
            &design_tokens::semantic::text::PRIMARY,
        )
    }

    /// Create a body text style.
    pub fn body(&self, text: impl Into<String>) -> RichText {
        self.styled_text(
            text,
            primitive::font_size::MD,
            &design_tokens::semantic::text::PRIMARY,
        )
    }

    /// Create a caption text style.
    pub fn caption(&self, text: impl Into<String>) -> RichText {
        self.styled_text(
            text,
            primitive::font_size::SM,
            &design_tokens::semantic::text::SECONDARY,
        )
    }

    /// Get the standard control height for this platform.
    pub fn control_height(&self) -> f32 {
        self.metrics().control_height
    }

    /// Get the touch target size for this platform.
    pub fn touch_target(&self) -> f32 {
        self.metrics().touch_target
    }

    /// Get the card corner radius for this platform.
    pub fn card_radius(&self) -> f32 {
        self.metrics().card_radius
    }

    /// Create egui corner radius from a radius value.
    pub fn corner_radius(&self, radius: f32) -> CornerRadius {
        CornerRadius::same(radius as u8)
    }

    /// Get spacing value by key (e.g., "4", "5", "6").
    pub fn spacing(&self, key: &str) -> f32 {
        match key {
            "0" => primitive::spacing::_0,
            "1" => primitive::spacing::_1,
            "2" => primitive::spacing::_2,
            "3" => primitive::spacing::_3,
            "4" => primitive::spacing::_4,
            "5" => primitive::spacing::_5,
            "6" => primitive::spacing::_6,
            "8" => primitive::spacing::_8,
            "10" => primitive::spacing::_10,
            "12" => primitive::spacing::_12,
            "16" => primitive::spacing::_16,
            "20" => primitive::spacing::_20,
            _ => primitive::spacing::_4,
        }
    }

    /// Apply the current theme to an egui context.
    ///
    /// This sets up egui's visual style to match the active design tokens.
    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let mode = self.color_mode();
        let mut style = (*ctx.style()).clone();

        style.visuals = if mode == ColorMode::Dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        style.visuals.panel_fill = self.color(&design_tokens::semantic::surface::PANEL);
        style.visuals.window_fill = self.color(&design_tokens::semantic::surface::DIALOG);
        style.visuals.extreme_bg_color = self.color(&design_tokens::semantic::surface::BACKGROUND);
        style.visuals.faint_bg_color = self.color(&design_tokens::semantic::surface::CARD);
        style.visuals.code_bg_color = self.color(&design_tokens::semantic::surface::CARD);

        style.visuals.widgets.noninteractive.fg_stroke.color =
            self.color(&design_tokens::semantic::text::PRIMARY);
        style.visuals.widgets.inactive.fg_stroke.color =
            self.color(&design_tokens::semantic::text::PRIMARY);
        style.visuals.widgets.hovered.fg_stroke.color =
            self.color(&design_tokens::semantic::text::PRIMARY);
        style.visuals.widgets.active.fg_stroke.color =
            self.color(&design_tokens::semantic::text::ON_ACCENT);

        style.visuals.widgets.inactive.bg_fill =
            self.color(&design_tokens::semantic::surface::INPUT);
        style.visuals.widgets.hovered.bg_fill =
            self.color(&design_tokens::semantic::surface::INPUT_HOVER);
        style.visuals.widgets.active.bg_fill =
            self.color(&design_tokens::semantic::accent::DEFAULT);

        style.visuals.selection.bg_fill = self.color(&design_tokens::semantic::interactive::SELECTED);
        style.visuals.selection.stroke.color = self.color(&design_tokens::semantic::accent::DEFAULT);

        style.visuals.hyperlink_color = self.color(&design_tokens::semantic::text::LINK);

        style.spacing.item_spacing = egui::vec2(self.spacing("3"), self.spacing("3"));
        style.spacing.button_padding = egui::vec2(self.spacing("4"), self.spacing("2"));
        style.spacing.indent = self.spacing("5");
        style.spacing.interact_size = egui::vec2(self.touch_target(), self.control_height());

        ctx.set_style(style);
    }
}

/// Convert a resolved design token color to egui Color32.
pub fn resolved_to_color32(color: &ResolvedColor) -> Color32 {
    let (r, g, b, a) = color.to_rgba8();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Convert a primitive RGB tuple to egui Color32.
pub fn rgb_to_color32(rgb: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_resolved_to_color32() {
        let resolved = ResolvedColor::Rgb(68, 119, 171);
        let color = resolved_to_color32(&resolved);
        assert_eq!(color, Color32::from_rgb(68, 119, 171));
    }

    #[test]
    fn test_resolved_rgba_to_color32() {
        // Test with full opacity to avoid premultiplication rounding
        let resolved = ResolvedColor::Rgba(68, 119, 171, 1.0);
        let color = resolved_to_color32(&resolved);
        assert_eq!(color.r(), 68);
        assert_eq!(color.g(), 119);
        assert_eq!(color.b(), 171);
        assert_eq!(color.a(), 255);

        // Test with partial opacity - Color32 premultiplies internally
        let resolved = ResolvedColor::Rgba(255, 255, 255, 0.5);
        let color = resolved_to_color32(&resolved);
        assert!((color.a() as i16 - 127).abs() <= 1);
    }

    #[test]
    fn test_component_context_color() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let color = ctx.color(&design_tokens::semantic::surface::BACKGROUND);
        assert_eq!(color, Color32::from_rgb(10, 12, 16));
    }

    #[test]
    fn test_component_context_metrics() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        assert_eq!(ctx.control_height(), 40.0);
        assert_eq!(ctx.touch_target(), 48.0);
    }

    #[test]
    fn test_component_context_spacing() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        assert_eq!(ctx.spacing("4"), 12.0);
        assert_eq!(ctx.spacing("5"), 16.0);
        assert_eq!(ctx.spacing("unknown"), 12.0);
    }
}
