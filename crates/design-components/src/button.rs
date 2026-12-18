//! Button components styled via design tokens.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Button, Response, RichText, Ui, Vec2};

/// Button variant determining visual style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Filled with accent color, high emphasis.
    Primary,
    /// Outlined with accent border, medium emphasis.
    Secondary,
    /// Text-only, low emphasis.
    Ghost,
    /// Filled with danger color for destructive actions.
    Danger,
}

/// Button size determining height and padding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Small,
    Medium,
    Large,
}

/// A themed button component.
///
/// Renders with platform-appropriate height, corner radius, and colors
/// resolved from the active design tokens.
pub struct ThemedButton<'a> {
    ctx: &'a ComponentContext<'a>,
    label: RichText,
    variant: ButtonVariant,
    size: ButtonSize,
    enabled: bool,
    full_width: bool,
}

impl<'a> ThemedButton<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, label: impl Into<String>) -> Self {
        Self {
            ctx,
            label: RichText::new(label.into()),
            variant: ButtonVariant::Primary,
            size: ButtonSize::Medium,
            enabled: true,
            full_width: false,
        }
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    /// Render the button and return the egui response.
    pub fn show(self, ui: &mut Ui) -> Response {
        let (bg, fg, border) = self.resolve_colors();
        let height = self.resolve_height();
        let radius = self.ctx.card_radius();

        let text_color = if self.enabled {
            fg
        } else {
            self.ctx.color(&semantic::text::DISABLED)
        };

        let bg_color = if self.enabled {
            bg
        } else {
            self.ctx.color(&semantic::interactive::DISABLED)
        };

        let label = self.label.color(text_color);
        let mut button = Button::new(label)
            .fill(bg_color)
            .stroke(egui::Stroke::new(1.0_f32, border))
            .corner_radius(egui::CornerRadius::same(radius as u8));

        if self.full_width {
            let avail = ui.available_width();
            button = button.min_size(Vec2::new(avail, height));
        } else {
            button = button.min_size(Vec2::new(0.0, height));
        }

        let response = ui.add_enabled(self.enabled, button);

        if self.ctx.metrics().haptic_enabled && response.clicked() {
            // Haptic feedback would be triggered by the platform layer
        }

        response
    }

    fn resolve_colors(&self) -> (egui::Color32, egui::Color32, egui::Color32) {
        match self.variant {
            ButtonVariant::Primary => (
                self.ctx.color(&semantic::accent::DEFAULT),
                self.ctx.color(&semantic::text::ON_ACCENT),
                self.ctx.color(&semantic::accent::DEFAULT),
            ),
            ButtonVariant::Secondary => (
                egui::Color32::TRANSPARENT,
                self.ctx.color(&semantic::accent::DEFAULT),
                self.ctx.color(&semantic::accent::DEFAULT),
            ),
            ButtonVariant::Ghost => (
                egui::Color32::TRANSPARENT,
                self.ctx.color(&semantic::text::PRIMARY),
                egui::Color32::TRANSPARENT,
            ),
            ButtonVariant::Danger => (
                self.ctx.color(&semantic::feedback::DANGER),
                self.ctx.color(&semantic::text::ON_ACCENT),
                self.ctx.color(&semantic::feedback::DANGER),
            ),
        }
    }

    fn resolve_height(&self) -> f32 {
        let base = self.ctx.control_height();
        match self.size {
            ButtonSize::Small => base * 0.8,
            ButtonSize::Medium => base,
            ButtonSize::Large => base * 1.25,
        }
    }
}

/// Convenience function for a primary button.
pub fn primary_button(
    ctx: &ComponentContext,
    ui: &mut Ui,
    label: impl Into<String>,
) -> Response {
    ThemedButton::new(ctx, label)
        .variant(ButtonVariant::Primary)
        .show(ui)
}

/// Convenience function for a secondary button.
pub fn secondary_button(
    ctx: &ComponentContext,
    ui: &mut Ui,
    label: impl Into<String>,
) -> Response {
    ThemedButton::new(ctx, label)
        .variant(ButtonVariant::Secondary)
        .show(ui)
}

/// Convenience function for a danger button.
pub fn danger_button(
    ctx: &ComponentContext,
    ui: &mut Ui,
    label: impl Into<String>,
) -> Response {
    ThemedButton::new(ctx, label)
        .variant(ButtonVariant::Danger)
        .show(ui)
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_button_variant_colors() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let btn = ThemedButton::new(&ctx, "Test").variant(ButtonVariant::Primary);
        let (bg, fg, _) = btn.resolve_colors();
        assert_ne!(bg, egui::Color32::TRANSPARENT);
        assert_ne!(fg, egui::Color32::TRANSPARENT);
    }

    #[test]
    fn test_button_size_height() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let small = ThemedButton::new(&ctx, "T").size(ButtonSize::Small);
        let medium = ThemedButton::new(&ctx, "T").size(ButtonSize::Medium);
        let large = ThemedButton::new(&ctx, "T").size(ButtonSize::Large);

        assert!(small.resolve_height() < medium.resolve_height());
        assert!(medium.resolve_height() < large.resolve_height());
    }
}
