//! Toggle/switch components styled via design tokens.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Response, RichText, Ui, Vec2};

/// A themed toggle switch.
///
/// Renders as a platform-appropriate switch with design token colors.
pub struct ThemedToggle<'a> {
    ctx: &'a ComponentContext<'a>,
    value: &'a mut bool,
    label: Option<String>,
    description: Option<String>,
}

impl<'a> ThemedToggle<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, value: &'a mut bool) -> Self {
        Self {
            ctx,
            value,
            label: None,
            description: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Render the toggle and return the egui response.
    pub fn show(self, ui: &mut Ui) -> Response {
        ui.horizontal(|ui| {
            let response = ui.add(egui::Checkbox::new(self.value, ""));

            if self.label.is_some() || self.description.is_some() {
                ui.vertical(|ui| {
                    if let Some(label) = &self.label {
                        ui.label(self.ctx.body(label));
                    }
                    if let Some(desc) = &self.description {
                        ui.label(self.ctx.caption(desc));
                    }
                });
            }

            response
        })
        .inner
    }
}

/// A segmented control for mutually exclusive options.
///
/// Renders a row of buttons where exactly one is selected.
pub struct SegmentedControl<'a, T: PartialEq + Copy> {
    ctx: &'a ComponentContext<'a>,
    value: &'a mut T,
    options: Vec<(T, String)>,
}

impl<'a, T: PartialEq + Copy> SegmentedControl<'a, T> {
    pub fn new(ctx: &'a ComponentContext<'a>, value: &'a mut T) -> Self {
        Self {
            ctx,
            value,
            options: Vec::new(),
        }
    }

    pub fn option(mut self, value: T, label: impl Into<String>) -> Self {
        self.options.push((value, label.into()));
        self
    }

    /// Render the segmented control and return the egui response.
    pub fn show(self, ui: &mut Ui) -> Response {
        let height = self.ctx.control_height();
        let radius = self.ctx.card_radius();

        ui.horizontal(|ui| {
            let mut response = ui.response();

            for (value, label) in &self.options {
                let selected = *self.value == *value;
                let bg = if selected {
                    self.ctx.color(&semantic::accent::DEFAULT)
                } else {
                    self.ctx.color(&semantic::surface::INPUT)
                };
                let fg = if selected {
                    self.ctx.color(&semantic::text::ON_ACCENT)
                } else {
                    self.ctx.color(&semantic::text::SECONDARY)
                };

                let btn = egui::Button::new(RichText::new(label).color(fg))
                    .fill(bg)
                    .corner_radius(radius)
                    .min_size(Vec2::new(0.0, height));

                let btn_response = ui.add(btn);
                if btn_response.clicked() {
                    *self.value = *value;
                }
                response = response.union(btn_response);
            }

            response
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_toggle_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let mut value = true;

        let toggle = ThemedToggle::new(&ctx, &mut value)
            .label("Enable HDR")
            .description("Automatically bracket exposures");

        assert_eq!(toggle.label, Some("Enable HDR".to_string()));
        assert_eq!(
            toggle.description,
            Some("Automatically bracket exposures".to_string())
        );
    }

    #[derive(PartialEq, Clone, Copy, Debug)]
    enum TestEnum {
        A,
        B,
        C,
    }

    #[test]
    fn test_segmented_control() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let mut value = TestEnum::A;

        let control = SegmentedControl::new(&ctx, &mut value)
            .option(TestEnum::A, "Option A")
            .option(TestEnum::B, "Option B")
            .option(TestEnum::C, "Option C");

        assert_eq!(control.options.len(), 3);
    }
}
