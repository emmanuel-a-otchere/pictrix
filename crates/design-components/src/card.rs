//! Card container components styled via design tokens.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Color32, Frame, Margin, Response, RichText, Ui};

/// Card elevation level affecting shadow and background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardElevation {
    None,
    Low,
    Medium,
    High,
}

/// A themed card container.
///
/// Provides a surface with platform-appropriate corner radius, padding,
/// and background color from the design token system.
pub struct ThemedCard<'a> {
    ctx: &'a ComponentContext<'a>,
    elevation: CardElevation,
    padding: Option<f32>,
    radius: Option<f32>,
    fill: Option<Color32>,
}

impl<'a> ThemedCard<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>) -> Self {
        Self {
            ctx,
            elevation: CardElevation::Low,
            padding: None,
            radius: None,
            fill: None,
        }
    }

    pub fn elevation(mut self, elevation: CardElevation) -> Self {
        self.elevation = elevation;
        self
    }

    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Render the card with the given content closure.
    pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
        let fill = self
            .fill
            .unwrap_or_else(|| self.ctx.color(&semantic::surface::CARD));
        let radius = self.radius.unwrap_or_else(|| self.ctx.card_radius());
        let padding = self.padding.unwrap_or_else(|| self.ctx.spacing("4"));

        let mut frame = Frame::new()
            .fill(fill)
            .corner_radius(egui::CornerRadius::same(radius as u8))
            .inner_margin(Margin::same(padding as i8));

        match self.elevation {
            CardElevation::None => {}
            CardElevation::Low => {
                frame = frame.shadow(egui::epaint::Shadow {
                    offset: [0, 1],
                    blur: 2,
                    spread: 0,
                    color: Color32::from_black_alpha(20),
                });
            }
            CardElevation::Medium => {
                frame = frame.shadow(egui::epaint::Shadow {
                    offset: [0, 2],
                    blur: 4,
                    spread: 0,
                    color: Color32::from_black_alpha(30),
                });
            }
            CardElevation::High => {
                frame = frame.shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 8,
                    spread: 0,
                    color: Color32::from_black_alpha(40),
                });
            }
        }

        frame.show(ui, add_contents).inner
    }
}

/// A section header inside a card.
pub struct CardHeader<'a> {
    ctx: &'a ComponentContext<'a>,
    title: String,
    subtitle: Option<String>,
}

impl<'a> CardHeader<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, title: impl Into<String>) -> Self {
        Self {
            ctx,
            title: title.into(),
            subtitle: None,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&self.title)
                    .size(design_tokens::primitive::font_size::MD)
                    .strong()
                    .color(self.ctx.color(&semantic::text::PRIMARY)),
            );
            if let Some(subtitle) = &self.subtitle {
                ui.label(self.ctx.caption(subtitle));
            }
        })
        .response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_card_defaults() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let card = ThemedCard::new(&ctx);
        assert_eq!(card.elevation, CardElevation::Low);
        assert!(card.padding.is_none());
        assert!(card.radius.is_none());
    }

    #[test]
    fn test_card_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let card = ThemedCard::new(&ctx)
            .elevation(CardElevation::High)
            .padding(24.0)
            .radius(16.0);
        assert_eq!(card.elevation, CardElevation::High);
        assert_eq!(card.padding, Some(24.0));
        assert_eq!(card.radius, Some(16.0));
    }
}
