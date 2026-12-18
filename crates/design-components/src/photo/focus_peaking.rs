//! Focus peaking overlay for manual focus assistance.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Color32, Pos2, Rect, Response, Sense, Ui, Vec2};

/// Focus distance zone for color-coded peaking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusZone {
    Near,
    Mid,
    Far,
}

impl FocusZone {
    /// Get the semantic token for this focus zone.
    pub fn token(&self) -> &'static design_tokens::ColorValue {
        match self {
            FocusZone::Near => &semantic::photo::FOCUS_NEAR,
            FocusZone::Mid => &semantic::photo::FOCUS_IN,
            FocusZone::Far => &semantic::photo::FOCUS_FAR,
        }
    }
}

/// A focus peaking overlay that highlights in-focus areas.
///
/// Renders colored outlines around high-contrast edges, with optional
/// distance-zone color coding for focus stacking workflows.
pub struct FocusPeakingOverlay<'a> {
    ctx: &'a ComponentContext<'a>,
    intensity: f32,
    zone: Option<FocusZone>,
    enabled: bool,
}

impl<'a> FocusPeakingOverlay<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>) -> Self {
        Self {
            ctx,
            intensity: 0.5,
            zone: None,
            enabled: true,
        }
    }

    /// Set peaking intensity (0.0 - 1.0).
    pub fn intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity.clamp(0.0, 1.0);
        self
    }

    /// Set the focus zone for color-coded peaking.
    pub fn zone(mut self, zone: FocusZone) -> Self {
        self.zone = Some(zone);
        self
    }

    /// Enable or disable the overlay.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Get the peaking color based on zone or default.
    pub fn peaking_color(&self) -> Color32 {
        match &self.zone {
            Some(zone) => self.ctx.color(zone.token()),
            None => self.ctx.color(&semantic::capture::FOCUS_PEAKING),
        }
    }

    /// Render the overlay within the given rectangle.
    ///
    /// In a real implementation, this would receive edge detection data
    /// from the GPU pipeline. Here we provide the rendering infrastructure.
    pub fn show(self, ui: &mut Ui, rect: Rect, edges: &[EdgePoint]) -> Response {
        let response = ui.allocate_rect(rect, Sense::hover());

        if !self.enabled || edges.is_empty() {
            return response;
        }

        let painter = ui.painter_at(rect);
        let color = self.peaking_color().linear_multiply(self.intensity);
        let stroke = egui::Stroke::new(2.0_f32, color);

        for edge in edges {
            let pos = Pos2::new(
                rect.left() + edge.x * rect.width(),
                rect.top() + edge.y * rect.height(),
            );
            painter.circle_stroke(pos, 3.0, stroke);
        }

        response
    }
}

/// A detected edge point for focus peaking visualization.
#[derive(Clone, Copy, Debug)]
pub struct EdgePoint {
    /// Normalized x coordinate (0.0 - 1.0).
    pub x: f32,
    /// Normalized y coordinate (0.0 - 1.0).
    pub y: f32,
    /// Edge strength (0.0 - 1.0).
    pub strength: f32,
}

/// Focus distance indicator bar for focus stacking capture.
pub struct FocusDistanceBar<'a> {
    ctx: &'a ComponentContext<'a>,
    current_distance: f32,
    near_limit: f32,
    far_limit: f32,
    captured_zones: Vec<FocusZone>,
}

impl<'a> FocusDistanceBar<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, current_distance: f32) -> Self {
        Self {
            ctx,
            current_distance,
            near_limit: 0.0,
            far_limit: 1.0,
            captured_zones: Vec::new(),
        }
    }

    pub fn limits(mut self, near: f32, far: f32) -> Self {
        self.near_limit = near;
        self.far_limit = far;
        self
    }

    pub fn captured(mut self, zones: Vec<FocusZone>) -> Self {
        self.captured_zones = zones;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let width = ui.available_width();
        let height = 8.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let painter = ui.painter_at(rect);

        // Track background
        let bg = self.ctx.color(&semantic::surface::INPUT);
        painter.rect_filled(rect, 4.0, bg);

        // Zone markers
        let zones = [
            (FocusZone::Near, 0.0, 0.33),
            (FocusZone::Mid, 0.33, 0.66),
            (FocusZone::Far, 0.66, 1.0),
        ];

        for (zone, start, end) in zones {
            let zx = rect.left() + start * rect.width();
            let zw = (end - start) * rect.width();
            let zrect =
                Rect::from_min_size(Pos2::new(zx, rect.top()), Vec2::new(zw, rect.height()));

            let captured = self.captured_zones.contains(&zone);
            let color = if captured {
                self.ctx.color(zone.token())
            } else {
                self.ctx.color(zone.token()).linear_multiply(0.3)
            };
            painter.rect_filled(zrect, 0.0, color);
        }

        // Current position indicator
        let normalized = (self.current_distance - self.near_limit)
            / (self.far_limit - self.near_limit).max(0.001);
        let indicator_x = rect.left() + normalized.clamp(0.0, 1.0) * rect.width();
        let indicator_color = self.ctx.color(&semantic::text::PRIMARY);
        painter.vline(
            indicator_x,
            rect.y_range(),
            egui::Stroke::new(2.0_f32, indicator_color),
        );

        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_focus_zone_tokens() {
        assert_eq!(FocusZone::Near.token(), &semantic::photo::FOCUS_NEAR);
        assert_eq!(FocusZone::Mid.token(), &semantic::photo::FOCUS_IN);
        assert_eq!(FocusZone::Far.token(), &semantic::photo::FOCUS_FAR);
    }

    #[test]
    fn test_focus_peaking_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let overlay = FocusPeakingOverlay::new(&ctx)
            .intensity(0.8)
            .zone(FocusZone::Near)
            .enabled(true);

        assert_eq!(overlay.intensity, 0.8);
        assert_eq!(overlay.zone, Some(FocusZone::Near));
        assert!(overlay.enabled);
    }

    #[test]
    fn test_intensity_clamping() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let overlay = FocusPeakingOverlay::new(&ctx).intensity(2.0);
        assert_eq!(overlay.intensity, 1.0);

        let overlay = FocusPeakingOverlay::new(&ctx).intensity(-1.0);
        assert_eq!(overlay.intensity, 0.0);
    }

    #[test]
    fn test_focus_distance_bar() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let bar = FocusDistanceBar::new(&ctx, 0.5)
            .limits(0.0, 1.0)
            .captured(vec![FocusZone::Near, FocusZone::Mid]);

        assert_eq!(bar.current_distance, 0.5);
        assert_eq!(bar.captured_zones.len(), 2);
    }
}
