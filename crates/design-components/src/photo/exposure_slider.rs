//! Exposure adjustment slider for photo editing.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Response, RichText, Ui};

/// A specialized slider for exposure compensation (-5.0 to +5.0 EV).
///
/// Displays EV values with proper formatting and color-coded feedback.
pub struct ExposureSlider<'a> {
    ctx: &'a ComponentContext<'a>,
    value: &'a mut f32,
    label: String,
    range: std::ops::RangeInclusive<f32>,
}

impl<'a> ExposureSlider<'a> {
    /// Create a new exposure slider with default range (-3.0 to +3.0 EV).
    pub fn new(ctx: &'a ComponentContext<'a>, value: &'a mut f32) -> Self {
        Self {
            ctx,
            value,
            label: "Exposure".to_string(),
            range: -3.0..=3.0,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn range(mut self, range: std::ops::RangeInclusive<f32>) -> Self {
        self.range = range;
        self
    }

    /// Render the exposure slider.
    pub fn show(self, ui: &mut Ui) -> Response {
        ui.horizontal(|ui| {
            ui.label(self.ctx.body(&self.label));

            let response = ui.add(
                egui::Slider::new(self.value, self.range)
                    .step_by(0.1_f64)
                    .show_value(false)
                    .custom_formatter(|v, _| format!("{:+.1} EV", v)),
            );

            let value_color = if *self.value > 0.0 {
                self.ctx.color(&semantic::photo::TEMPERATURE_WARM)
            } else if *self.value < 0.0 {
                self.ctx.color(&semantic::photo::TEMPERATURE_COOL)
            } else {
                self.ctx.color(&semantic::text::TERTIARY)
            };

            ui.label(
                RichText::new(format!("{:+.1}", *self.value))
                    .size(design_tokens::primitive::font_size::SM)
                    .color(value_color)
                    .monospace(),
            );

            response
        })
        .inner
    }
}

/// A white balance temperature slider (cool to warm).
pub struct TemperatureSlider<'a> {
    ctx: &'a ComponentContext<'a>,
    value: &'a mut f32,
    label: String,
}

impl<'a> TemperatureSlider<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, value: &'a mut f32) -> Self {
        Self {
            ctx,
            value,
            label: "Temperature".to_string(),
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        ui.horizontal(|ui| {
            ui.label(self.ctx.body(&self.label));

            let response = ui.add(
                egui::Slider::new(self.value, -100.0_f32..=100.0_f32)
                    .show_value(false)
                    .custom_formatter(|v, _| {
                        if v < -10.0 {
                            format!("{} K cooler", (-v * 50.0) as i32)
                        } else if v > 10.0 {
                            format!("{} K warmer", (v * 50.0) as i32)
                        } else {
                            "Neutral".to_string()
                        }
                    }),
            );

            // Color preview bar
            let bar_color = if *self.value < 0.0 {
                self.ctx
                    .color(&semantic::photo::TEMPERATURE_COOL)
                    .linear_multiply(1.0 + *self.value / 100.0)
            } else if *self.value > 0.0 {
                self.ctx
                    .color(&semantic::photo::TEMPERATURE_WARM)
                    .linear_multiply(*self.value / 100.0)
            } else {
                self.ctx.color(&semantic::photo::TEMPERATURE_NEUTRAL)
            };

            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(24.0, self.ctx.control_height() * 0.5),
                egui::Sense::hover(),
            );
            ui.painter()
                .rect_filled(rect, 2.0, bar_color);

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
    fn test_exposure_slider_defaults() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let mut value = 0.0f32;

        let slider = ExposureSlider::new(&ctx, &mut value);
        assert_eq!(slider.label, "Exposure");
        assert_eq!(*slider.range.start(), -3.0);
        assert_eq!(*slider.range.end(), 3.0);
    }

    #[test]
    fn test_temperature_slider() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let mut value = 0.0f32;

        let slider = TemperatureSlider::new(&ctx, &mut value).label("WB Temp");
        assert_eq!(slider.label, "WB Temp");
    }
}
