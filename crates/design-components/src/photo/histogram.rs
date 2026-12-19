//! Histogram visualization component.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Color32, Pos2, Rect, Response, Sense, Ui, Vec2};

/// Channel selection for histogram display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistogramChannel {
    Luminance,
    Red,
    Green,
    Blue,
    Rgb,
}

/// Histogram data with 256 bins per channel.
#[derive(Clone, Debug)]
pub struct HistogramData {
    pub luminance: [u32; 256],
    pub red: [u32; 256],
    pub green: [u32; 256],
    pub blue: [u32; 256],
}

impl Default for HistogramData {
    fn default() -> Self {
        Self {
            luminance: [0; 256],
            red: [0; 256],
            green: [0; 256],
            blue: [0; 256],
        }
    }
}

impl HistogramData {
    /// Find the maximum bin value across all channels for normalization.
    pub fn max_value(&self) -> u32 {
        let lum_max = *self.luminance.iter().max().unwrap_or(&0);
        let r_max = *self.red.iter().max().unwrap_or(&0);
        let g_max = *self.green.iter().max().unwrap_or(&0);
        let b_max = *self.blue.iter().max().unwrap_or(&0);
        lum_max.max(r_max).max(g_max).max(b_max).max(1)
    }
}

/// A themed histogram visualization.
///
/// Renders RGB/luminance histogram with design token colors.
pub struct HistogramView<'a> {
    ctx: &'a ComponentContext<'a>,
    data: &'a HistogramData,
    channel: HistogramChannel,
    height: f32,
    show_clipping: bool,
}

impl<'a> HistogramView<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, data: &'a HistogramData) -> Self {
        Self {
            ctx,
            data,
            channel: HistogramChannel::Rgb,
            height: 120.0,
            show_clipping: true,
        }
    }

    pub fn channel(mut self, channel: HistogramChannel) -> Self {
        self.channel = channel;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn show_clipping(mut self, show: bool) -> Self {
        self.show_clipping = show;
        self
    }

    /// Render the histogram.
    pub fn show(self, ui: &mut Ui) -> Response {
        let width = ui.available_width();
        let height = self.height;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());

        let painter = ui.painter_at(rect);

        // Background
        let bg = self.ctx.color(&semantic::photo::CANVAS_BACKDROP);
        painter.rect_filled(rect, 4.0, bg);

        let max_val = self.data.max_value() as f32;
        let bin_width = rect.width() / 256.0;

        match self.channel {
            HistogramChannel::Luminance => {
                self.draw_channel(
                    &painter,
                    rect,
                    &self.data.luminance,
                    max_val,
                    bin_width,
                    self.ctx.color(&semantic::photo::HISTOGRAM_LUM),
                );
            }
            HistogramChannel::Red => {
                self.draw_channel(
                    &painter,
                    rect,
                    &self.data.red,
                    max_val,
                    bin_width,
                    self.ctx.color(&semantic::photo::HISTOGRAM_R),
                );
            }
            HistogramChannel::Green => {
                self.draw_channel(
                    &painter,
                    rect,
                    &self.data.green,
                    max_val,
                    bin_width,
                    self.ctx.color(&semantic::photo::HISTOGRAM_G),
                );
            }
            HistogramChannel::Blue => {
                self.draw_channel(
                    &painter,
                    rect,
                    &self.data.blue,
                    max_val,
                    bin_width,
                    self.ctx.color(&semantic::photo::HISTOGRAM_B),
                );
            }
            HistogramChannel::Rgb => {
                self.draw_channel(
                    &painter,
                    rect,
                    &self.data.red,
                    max_val,
                    bin_width,
                    self.ctx
                        .color(&semantic::photo::HISTOGRAM_R)
                        .linear_multiply(0.7),
                );
                self.draw_channel(
                    &painter,
                    rect,
                    &self.data.green,
                    max_val,
                    bin_width,
                    self.ctx
                        .color(&semantic::photo::HISTOGRAM_G)
                        .linear_multiply(0.7),
                );
                self.draw_channel(
                    &painter,
                    rect,
                    &self.data.blue,
                    max_val,
                    bin_width,
                    self.ctx
                        .color(&semantic::photo::HISTOGRAM_B)
                        .linear_multiply(0.7),
                );
            }
        }

        // Clipping indicators
        if self.show_clipping {
            let clip_w = 4.0;
            let shadow_clip = self.data.luminance[0] > 0
                || self.data.red[0] > 0
                || self.data.green[0] > 0
                || self.data.blue[0] > 0;
            let highlight_clip = self.data.luminance[255] > 0
                || self.data.red[255] > 0
                || self.data.green[255] > 0
                || self.data.blue[255] > 0;

            if shadow_clip {
                let r = Rect::from_min_size(rect.left_top(), Vec2::new(clip_w, rect.height()));
                painter.rect_filled(r, 0.0, self.ctx.color(&semantic::photo::CLIPPING_SHADOW));
            }
            if highlight_clip {
                let r = Rect::from_min_size(
                    Pos2::new(rect.right() - clip_w, rect.top()),
                    Vec2::new(clip_w, rect.height()),
                );
                painter.rect_filled(r, 0.0, self.ctx.color(&semantic::photo::CLIPPING_HIGHLIGHT));
            }
        }

        response
    }

    fn draw_channel(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        data: &[u32; 256],
        max_val: f32,
        bin_width: f32,
        color: Color32,
    ) {
        for (i, &count) in data.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let normalized = count as f32 / max_val;
            let bar_height = normalized * rect.height();
            let x = rect.left() + i as f32 * bin_width;
            let bar_rect = Rect::from_min_size(
                Pos2::new(x, rect.bottom() - bar_height),
                Vec2::new(bin_width.max(1.0), bar_height),
            );
            painter.rect_filled(bar_rect, 0.0, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_histogram_data_default() {
        let data = HistogramData::default();
        assert_eq!(data.max_value(), 1);
    }

    #[test]
    fn test_histogram_max_value() {
        let mut data = HistogramData::default();
        data.luminance[128] = 1000;
        data.red[64] = 500;
        assert_eq!(data.max_value(), 1000);
    }

    #[test]
    fn test_histogram_view_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let data = HistogramData::default();

        let view = HistogramView::new(&ctx, &data)
            .channel(HistogramChannel::Luminance)
            .height(200.0)
            .show_clipping(false);

        assert_eq!(view.channel, HistogramChannel::Luminance);
        assert_eq!(view.height, 200.0);
        assert!(!view.show_clipping);
    }
}
