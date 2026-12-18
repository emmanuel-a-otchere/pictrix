//! Slider components styled via design tokens.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Response, RichText, Ui};

/// A themed slider with label and value display.
///
/// Wraps egui's slider with design token styling and optional
/// label/value rendering.
pub struct ThemedSlider<'a> {
    ctx: &'a ComponentContext<'a>,
    value: &'a mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: Option<String>,
    suffix: Option<String>,
    step: f32,
    show_value: bool,
}

impl<'a> ThemedSlider<'a> {
    pub fn new(
        ctx: &'a ComponentContext<'a>,
        value: &'a mut f32,
        range: std::ops::RangeInclusive<f32>,
    ) -> Self {
        Self {
            ctx,
            value,
            range,
            label: None,
            suffix: None,
            step: 1.0,
            show_value: true,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = Some(suffix.into());
        self
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    /// Render the slider and return the egui response.
    pub fn show(self, ui: &mut Ui) -> Response {
        ui.horizontal(|ui| {
            if let Some(label) = &self.label {
                ui.label(self.ctx.body(label));
            }

            let slider = egui::Slider::new(self.value, self.range)
                .step_by(self.step as f64)
                .show_value(false);

            let response = ui.add(slider);

            if self.show_value {
                let display = if let Some(suffix) = &self.suffix {
                    format!("{:.0}{}", *self.value, suffix)
                } else {
                    format!("{:.0}", *self.value)
                };
                ui.label(
                    RichText::new(display)
                        .size(design_tokens::primitive::font_size::SM)
                        .color(self.ctx.color(&semantic::text::SECONDARY)),
                );
            }

            response
        })
        .inner
    }
}

/// A bipolar slider (-100 to +100) commonly used for photo adjustments.
pub struct BipolarSlider<'a> {
    ctx: &'a ComponentContext<'a>,
    value: &'a mut f32,
    label: String,
}

impl<'a> BipolarSlider<'a> {
    pub fn new(
        ctx: &'a ComponentContext<'a>,
        value: &'a mut f32,
        label: impl Into<String>,
    ) -> Self {
        Self {
            ctx,
            value,
            label: label.into(),
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        ui.horizontal(|ui| {
            ui.label(self.ctx.body(&self.label));

            let response = ui.add(
                egui::Slider::new(self.value, -100.0_f32..=100.0_f32)
                    .show_value(false)
                    .custom_formatter(|v, _| {
                        if v.abs() < 0.5 {
                            "0".to_string()
                        } else if v > 0.0 {
                            format!("+{}", v.round())
                        } else {
                            format!("{}", v.round())
                        }
                    }),
            );

            ui.label(
                RichText::new(format!("{:+.0}", *self.value))
                    .size(design_tokens::primitive::font_size::SM)
                    .color(if *self.value == 0.0 {
                        self.ctx.color(&semantic::text::TERTIARY)
                    } else {
                        self.ctx.color(&semantic::accent::DEFAULT)
                    }),
            );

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
    fn test_slider_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let mut value = 50.0f32;

        let slider = ThemedSlider::new(&ctx, &mut value, 0.0..=100.0)
            .label("Exposure")
            .suffix(" EV")
            .step(0.5);

        assert_eq!(slider.label, Some("Exposure".to_string()));
        assert_eq!(slider.suffix, Some(" EV".to_string()));
        assert_eq!(slider.step, 0.5);
    }

    #[test]
    fn test_bipolar_slider() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let mut value = 0.0f32;

        let slider = BipolarSlider::new(&ctx, &mut value, "Temperature");
        assert_eq!(slider.label, "Temperature");
    }
}
