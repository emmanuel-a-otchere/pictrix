//! Fusion preview component for stacked image review.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Color32, Pos2, Rect, Response, RichText, Sense, Ui, Vec2};

/// Fusion blend mode for preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FusionMode {
    /// Show the final fused result.
    Result,
    /// Show a specific source frame.
    Source(usize),
    /// Show difference between result and source.
    Difference(usize),
    /// Show ghost areas highlighted.
    GhostMap,
    /// Show depth map (focus stacking).
    DepthMap,
}

/// A preview viewport for fused/stacked images.
///
/// Provides side-by-side or overlay comparison of source frames
/// and the fused result, with ghost/depth visualization overlays.
pub struct FusionPreview<'a> {
    ctx: &'a ComponentContext<'a>,
    mode: FusionMode,
    #[allow(dead_code)]
    frame_count: usize,
    ghost_areas: &'a [GhostArea],
    seam_lines: &'a [SeamLine],
    zoom: f32,
}

/// A detected ghost area in the fused image.
#[derive(Clone, Debug)]
pub struct GhostArea {
    /// Normalized bounding box (x, y, width, height).
    pub bounds: (f32, f32, f32, f32),
    /// Ghost severity (0.0 - 1.0).
    pub severity: f32,
}

/// A detected seam line in panorama stitching.
#[derive(Clone, Debug)]
pub struct SeamLine {
    /// Start point (normalized).
    pub start: (f32, f32),
    /// End point (normalized).
    pub end: (f32, f32),
    /// Seam quality (0.0 - 1.0, higher is better).
    pub quality: f32,
}

impl<'a> FusionPreview<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, frame_count: usize) -> Self {
        Self {
            ctx,
            mode: FusionMode::Result,
            frame_count,
            ghost_areas: &[],
            seam_lines: &[],
            zoom: 1.0,
        }
    }

    pub fn mode(mut self, mode: FusionMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn ghost_areas(mut self, areas: &'a [GhostArea]) -> Self {
        self.ghost_areas = areas;
        self
    }

    pub fn seam_lines(mut self, lines: &'a [SeamLine]) -> Self {
        self.seam_lines = lines;
        self
    }

    pub fn zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom.max(0.1);
        self
    }

    /// Render the fusion preview viewport.
    ///
    /// In a real implementation, the image data would be provided
    /// via a texture handle from the GPU pipeline.
    pub fn show(
        self,
        ui: &mut Ui,
        texture: Option<egui::TextureId>,
        image_size: Vec2,
    ) -> Response {
        let available = ui.available_size();
        let aspect = image_size.x / image_size.y.max(1.0);
        let display_size = calculate_aspect_fit(available, aspect) * self.zoom;

        let (rect, response) = ui.allocate_exact_size(display_size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // Background
        let bg = self.ctx.color(&semantic::photo::CANVAS_BACKDROP);
        painter.rect_filled(rect, 4.0, bg);

        // Image texture
        if let Some(tex_id) = texture {
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
            painter.image(tex_id, rect, uv, Color32::WHITE);
        } else {
            // Placeholder
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Preview",
                egui::FontId::proportional(14.0),
                self.ctx.color(&semantic::text::TERTIARY),
            );
        }

        // Ghost area overlays
        if matches!(self.mode, FusionMode::GhostMap | FusionMode::Result) {
            for ghost in self.ghost_areas {
                self.draw_ghost_area(&painter, rect, ghost);
            }
        }

        // Seam line overlays
        if !self.seam_lines.is_empty() {
            for seam in self.seam_lines {
                self.draw_seam_line(&painter, rect, seam);
            }
        }

        // Mode indicator badge
        self.draw_mode_badge(&painter, rect);

        response
    }

    fn draw_ghost_area(&self, painter: &egui::Painter, rect: Rect, ghost: &GhostArea) {
        let (x, y, w, h) = ghost.bounds;
        let ghost_rect = Rect::from_min_size(
            Pos2::new(rect.left() + x * rect.width(), rect.top() + y * rect.height()),
            Vec2::new(w * rect.width(), h * rect.height()),
        );

        let color = self
            .ctx
            .color(&semantic::stacking::GHOST_AREA)
            .linear_multiply(ghost.severity);
        painter.rect_filled(ghost_rect, 4.0, color);
        painter.rect_stroke(
            ghost_rect,
            4.0,
            egui::Stroke::new(1.5_f32, self.ctx.color(&semantic::feedback::DANGER)),
            egui::StrokeKind::Inside,
        );
    }

    fn draw_seam_line(&self, painter: &egui::Painter, rect: Rect, seam: &SeamLine) {
        let start = Pos2::new(
            rect.left() + seam.start.0 * rect.width(),
            rect.top() + seam.start.1 * rect.height(),
        );
        let end = Pos2::new(
            rect.left() + seam.end.0 * rect.width(),
            rect.top() + seam.end.1 * rect.height(),
        );

        let color = if seam.quality > 0.7 {
            self.ctx.color(&semantic::feedback::SUCCESS)
        } else if seam.quality > 0.4 {
            self.ctx.color(&semantic::stacking::SEAM_LINE)
        } else {
            self.ctx.color(&semantic::feedback::DANGER)
        };

        painter.line_segment([start, end], egui::Stroke::new(2.0_f32, color));
    }

    fn draw_mode_badge(&self, painter: &egui::Painter, rect: Rect) {
        let label = match &self.mode {
            FusionMode::Result => "Fused",
            FusionMode::Source(i) => return self.draw_source_badge(painter, rect, *i),
            FusionMode::Difference(i) => return self.draw_diff_badge(painter, rect, *i),
            FusionMode::GhostMap => "Ghost Map",
            FusionMode::DepthMap => "Depth Map",
        };

        let badge_size = Vec2::new(64.0, 20.0);
        let badge_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
            badge_size,
        );

        let badge_color = self.ctx.color(&semantic::stacking::HDR_BADGE);
        painter.rect_filled(badge_rect, 4.0, badge_color);
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(10.0),
            self.ctx.color(&semantic::text::ON_ACCENT),
        );
    }

    fn draw_source_badge(&self, painter: &egui::Painter, rect: Rect, index: usize) {
        let label = format!("Frame {}", index + 1);
        let badge_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
            Vec2::new(64.0, 20.0),
        );
        let badge_color = self.ctx.color(&semantic::surface::TOOLTIP);
        painter.rect_filled(badge_rect, 4.0, badge_color);
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(10.0),
            self.ctx.color(&semantic::text::PRIMARY),
        );
    }

    fn draw_diff_badge(&self, painter: &egui::Painter, rect: Rect, index: usize) {
        let label = format!("Diff vs {}", index + 1);
        let badge_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
            Vec2::new(80.0, 20.0),
        );
        let badge_color = self.ctx.color(&semantic::feedback::WARNING);
        painter.rect_filled(badge_rect, 4.0, badge_color);
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(10.0),
            self.ctx.color(&semantic::text::ON_ACCENT),
        );
    }
}

/// Mode selector strip for fusion preview.
pub struct FusionModeSelector<'a> {
    ctx: &'a ComponentContext<'a>,
    mode: &'a mut FusionMode,
    frame_count: usize,
}

impl<'a> FusionModeSelector<'a> {
    pub fn new(
        ctx: &'a ComponentContext<'a>,
        mode: &'a mut FusionMode,
        frame_count: usize,
    ) -> Self {
        Self {
            ctx,
            mode,
            frame_count,
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        ui.horizontal(|ui| {
            let mut response = ui.response();

            let modes = [
                (FusionMode::Result, "Result"),
                (FusionMode::GhostMap, "Ghosts"),
                (FusionMode::DepthMap, "Depth"),
            ];

            for (mode, label) in modes {
                let selected = std::mem::discriminant(self.mode) == std::mem::discriminant(&mode);
                let btn_response = self.mode_button(ui, label, selected);
                if btn_response.clicked() {
                    *self.mode = mode;
                }
                response = response.union(btn_response);
            }

            // Source frame buttons
            for i in 0..self.frame_count.min(5) {
                let mode = FusionMode::Source(i);
                let selected = matches!(self.mode, FusionMode::Source(idx) if *idx == i);
                let label = format!("F{}", i + 1);
                let btn_response = self.mode_button(ui, &label, selected);
                if btn_response.clicked() {
                    *self.mode = mode;
                }
                response = response.union(btn_response);
            }

            response
        })
        .inner
    }

    fn mode_button(&self, ui: &mut Ui, label: &str, selected: bool) -> Response {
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

        ui.add(
            egui::Button::new(RichText::new(label).size(11.0).color(fg))
                .fill(bg)
                .corner_radius(4.0)
                .min_size(Vec2::new(0.0, 28.0)),
        )
    }
}

/// Calculate aspect-fit size within available space.
fn calculate_aspect_fit(available: Vec2, aspect: f32) -> Vec2 {
    let avail_aspect = available.x / available.y.max(1.0);
    if aspect > avail_aspect {
        Vec2::new(available.x, available.x / aspect)
    } else {
        Vec2::new(available.y * aspect, available.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_fusion_preview_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let preview = FusionPreview::new(&ctx, 3)
            .mode(FusionMode::GhostMap)
            .zoom(2.0);

        assert_eq!(preview.frame_count, 3);
        assert!(matches!(preview.mode, FusionMode::GhostMap));
        assert_eq!(preview.zoom, 2.0);
    }

    #[test]
    fn test_ghost_area() {
        let ghost = GhostArea {
            bounds: (0.1, 0.1, 0.3, 0.2),
            severity: 0.8,
        };
        assert_eq!(ghost.bounds.0, 0.1);
        assert_eq!(ghost.severity, 0.8);
    }

    #[test]
    fn test_seam_line() {
        let seam = SeamLine {
            start: (0.0, 0.5),
            end: (1.0, 0.5),
            quality: 0.9,
        };
        assert_eq!(seam.start.0, 0.0);
        assert_eq!(seam.quality, 0.9);
    }

    #[test]
    fn test_aspect_fit() {
        let available = Vec2::new(400.0, 300.0);

        // Wide image
        let size = calculate_aspect_fit(available, 16.0 / 9.0);
        assert_eq!(size.x, 400.0);
        assert!((size.y - 225.0).abs() < 1.0);

        // Tall image
        let size = calculate_aspect_fit(available, 9.0 / 16.0);
        assert_eq!(size.y, 300.0);
        assert!((size.x - 168.75).abs() < 1.0);
    }

    #[test]
    fn test_zoom_clamping() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let preview = FusionPreview::new(&ctx, 1).zoom(0.0);
        assert_eq!(preview.zoom, 0.1);
    }
}
