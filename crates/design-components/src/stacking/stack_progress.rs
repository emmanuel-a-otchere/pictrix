//! Stack processing progress visualization.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Color32, Pos2, Rect, Response, RichText, Sense, Ui, Vec2};

/// Status of a stacking operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackStatus {
    Idle,
    Aligning,
    Merging,
    Refining,
    Complete,
    Failed,
}

impl StackStatus {
    pub fn label(&self) -> &'static str {
        match self {
            StackStatus::Idle => "Ready",
            StackStatus::Aligning => "Aligning frames...",
            StackStatus::Merging => "Merging exposures...",
            StackStatus::Refining => "Refining details...",
            StackStatus::Complete => "Complete",
            StackStatus::Failed => "Failed",
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self,
            StackStatus::Aligning | StackStatus::Merging | StackStatus::Refining
        )
    }
}

/// A progress indicator for stacking operations.
///
/// Shows phase-by-phase progress with animated indicators
/// for alignment, merging, and refinement stages.
pub struct StackProgressView<'a> {
    ctx: &'a ComponentContext<'a>,
    status: StackStatus,
    progress: f32,
    frame_count: usize,
    current_frame: usize,
    message: Option<String>,
}

impl<'a> StackProgressView<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, status: StackStatus) -> Self {
        Self {
            ctx,
            status,
            progress: 0.0,
            frame_count: 0,
            current_frame: 0,
            message: None,
        }
    }

    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress.clamp(0.0, 1.0);
        self
    }

    pub fn frames(mut self, current: usize, total: usize) -> Self {
        self.current_frame = current;
        self.frame_count = total;
        self
    }

    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Render the stack progress view.
    pub fn show(self, ui: &mut Ui) -> Response {
        ui.vertical(|ui| {
            // Status label
            ui.horizontal(|ui| {
                let status_color = self.status_color();
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 4.0, status_color);

                ui.label(
                    RichText::new(self.status.label())
                        .strong()
                        .color(self.ctx.color(&semantic::text::PRIMARY)),
                );
            });

            // Progress bar
            if self.status.is_active() || self.status == StackStatus::Complete {
                ui.add_space(self.ctx.spacing("2"));
                self.show_progress_bar(ui);
            }

            // Frame counter
            if self.frame_count > 0 {
                ui.label(self.ctx.caption(format!(
                    "Frame {} of {}",
                    self.current_frame, self.frame_count
                )));
            }

            // Custom message
            if let Some(msg) = &self.message {
                ui.label(self.ctx.caption(msg));
            }
        })
        .response
    }

    fn show_progress_bar(&self, ui: &mut Ui) {
        let width = ui.available_width();
        let height = 6.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let painter = ui.painter_at(rect);

        // Track
        let track_color = self.ctx.color(&semantic::surface::INPUT);
        painter.rect_filled(rect, 3.0, track_color);

        // Fill
        let fill_width = rect.width() * self.progress;
        if fill_width > 0.0 {
            let fill_rect = Rect::from_min_size(rect.left_top(), Vec2::new(fill_width, height));
            let fill_color = self.status_color();
            painter.rect_filled(fill_rect, 3.0, fill_color);
        }

        // Phase markers
        let phases = [0.33, 0.66];
        for &phase in &phases {
            let x = rect.left() + phase * rect.width();
            painter.vline(
                x,
                rect.y_range(),
                egui::Stroke::new(1.0_f32, self.ctx.color(&semantic::border::DEFAULT)),
            );
        }
    }

    fn status_color(&self) -> Color32 {
        match self.status {
            StackStatus::Idle => self.ctx.color(&semantic::text::TERTIARY),
            StackStatus::Aligning => self.ctx.color(&semantic::stacking::HDR_BADGE),
            StackStatus::Merging => self.ctx.color(&semantic::accent::DEFAULT),
            StackStatus::Refining => self.ctx.color(&semantic::stacking::FOCUS_BADGE),
            StackStatus::Complete => self.ctx.color(&semantic::feedback::SUCCESS),
            StackStatus::Failed => self.ctx.color(&semantic::feedback::DANGER),
        }
    }
}

/// A circular progress indicator for compact spaces.
pub struct StackProgressRing<'a> {
    ctx: &'a ComponentContext<'a>,
    progress: f32,
    size: f32,
    label: Option<String>,
}

impl<'a> StackProgressRing<'a> {
    pub fn new(ctx: &'a ComponentContext<'a>, progress: f32) -> Self {
        Self {
            ctx,
            progress: progress.clamp(0.0, 1.0),
            size: 48.0,
            label: None,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(self.size, self.size), Sense::hover());
        let painter = ui.painter_at(rect);
        let center = rect.center();
        let radius = self.size / 2.0 - 4.0;

        // Track circle
        let track_color = self.ctx.color(&semantic::surface::INPUT);
        painter.circle_stroke(center, radius, egui::Stroke::new(4.0_f32, track_color));

        // Progress arc
        if self.progress > 0.0 {
            let progress_color = self.ctx.color(&semantic::accent::DEFAULT);
            let start_angle = -std::f32::consts::FRAC_PI_2;

            let steps = 32;
            for i in 0..steps {
                let t0 = i as f32 / steps as f32;
                let t1 = (i + 1) as f32 / steps as f32;
                if t0 > self.progress {
                    break;
                }
                let a0 = start_angle + t0 * std::f32::consts::TAU;
                let a1 = start_angle + t1.min(self.progress) * std::f32::consts::TAU;
                let p0 = Pos2::new(center.x + radius * a0.cos(), center.y + radius * a0.sin());
                let p1 = Pos2::new(center.x + radius * a1.cos(), center.y + radius * a1.sin());
                painter.line_segment([p0, p1], egui::Stroke::new(4.0_f32, progress_color));
            }
        }

        // Center label
        let label_text = self
            .label
            .unwrap_or_else(|| format!("{}%", (self.progress * 100.0) as i32));
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            label_text,
            egui::FontId::proportional(12.0),
            self.ctx.color(&semantic::text::PRIMARY),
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
    fn test_stack_status_labels() {
        assert_eq!(StackStatus::Idle.label(), "Ready");
        assert_eq!(StackStatus::Aligning.label(), "Aligning frames...");
        assert_eq!(StackStatus::Complete.label(), "Complete");
    }

    #[test]
    fn test_stack_status_is_active() {
        assert!(!StackStatus::Idle.is_active());
        assert!(StackStatus::Aligning.is_active());
        assert!(StackStatus::Merging.is_active());
        assert!(StackStatus::Refining.is_active());
        assert!(!StackStatus::Complete.is_active());
        assert!(!StackStatus::Failed.is_active());
    }

    #[test]
    fn test_stack_progress_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let view = StackProgressView::new(&ctx, StackStatus::Merging)
            .progress(0.5)
            .frames(3, 5)
            .message("Processing highlights...");

        assert_eq!(view.progress, 0.5);
        assert_eq!(view.current_frame, 3);
        assert_eq!(view.frame_count, 5);
        assert_eq!(view.message, Some("Processing highlights...".to_string()));
    }

    #[test]
    fn test_progress_clamping() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let view = StackProgressView::new(&ctx, StackStatus::Merging).progress(1.5);
        assert_eq!(view.progress, 1.0);

        let view = StackProgressView::new(&ctx, StackStatus::Merging).progress(-0.5);
        assert_eq!(view.progress, 0.0);
    }

    #[test]
    fn test_progress_ring() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);

        let ring = StackProgressRing::new(&ctx, 0.75).size(64.0).label("75%");

        assert_eq!(ring.progress, 0.75);
        assert_eq!(ring.size, 64.0);
        assert_eq!(ring.label, Some("75%".to_string()));
    }
}
