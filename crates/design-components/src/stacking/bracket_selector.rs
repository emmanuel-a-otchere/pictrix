//! Bracket configuration selector for HDR, focus, and exposure stacking.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Pos2, Response, RichText, Sense, Ui, Vec2};

/// Type of bracketing workflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BracketType {
    /// Multi-exposure bracketing for HDR.
    Exposure,
    /// Multi-focal bracketing for focus stacking.
    Focus,
    /// Burst capture for super-resolution.
    Burst,
    /// Night mode long-exposure stacking.
    Night,
}

impl BracketType {
    /// Get the badge color token for this bracket type.
    pub fn badge_token(&self) -> &'static design_tokens::ColorValue {
        match self {
            BracketType::Exposure => &semantic::stacking::HDR_BADGE,
            BracketType::Focus => &semantic::stacking::FOCUS_BADGE,
            BracketType::Burst => &semantic::stacking::BURST_BADGE,
            BracketType::Night => &semantic::stacking::NIGHT_BADGE,
        }
    }

    /// Get the display label for this bracket type.
    pub fn label(&self) -> &'static str {
        match self {
            BracketType::Exposure => "HDR",
            BracketType::Focus => "Focus",
            BracketType::Burst => "Burst",
            BracketType::Night => "Night",
        }
    }
}

/// Status of an individual bracket frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStatus {
    Pending,
    Active,
    Complete,
    Failed,
}

/// A bracket frame configuration.
#[derive(Clone, Debug)]
pub struct BracketFrame {
    pub index: usize,
    pub ev_offset: f32,
    pub focus_distance: Option<f32>,
    pub status: FrameStatus,
}

impl BracketFrame {
    pub fn exposure(index: usize, ev_offset: f32) -> Self {
        Self {
            index,
            ev_offset,
            focus_distance: None,
            status: FrameStatus::Pending,
        }
    }

    pub fn focus(index: usize, focus_distance: f32) -> Self {
        Self {
            index,
            ev_offset: 0.0,
            focus_distance: Some(focus_distance),
            status: FrameStatus::Pending,
        }
    }
}

/// A bracket strip selector showing individual frames.
///
/// Displays a horizontal strip of frame indicators with status colors,
/// used during capture and review of bracketed sequences.
pub struct BracketSelector<'a> {
    ctx: &'a ComponentContext<'a>,
    bracket_type: BracketType,
    frames: &'a [BracketFrame],
    selected: Option<usize>,
    on_select: Option<Box<dyn Fn(usize) + 'a>>,
}

impl<'a> BracketSelector<'a> {
    pub fn new(
        ctx: &'a ComponentContext<'a>,
        bracket_type: BracketType,
        frames: &'a [BracketFrame],
    ) -> Self {
        Self {
            ctx,
            bracket_type,
            frames,
            selected: None,
            on_select: None,
        }
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
        self
    }

    pub fn on_select(mut self, callback: impl Fn(usize) + 'a) -> Self {
        self.on_select = Some(Box::new(callback));
        self
    }

    /// Render the bracket selector strip.
    pub fn show(self, ui: &mut Ui) -> Response {
        ui.vertical(|ui| {
            // Type badge
            ui.horizontal(|ui| {
                let badge_color = self.ctx.color(self.bracket_type.badge_token());
                let (badge_rect, _) = ui.allocate_exact_size(
                    Vec2::new(48.0, 20.0),
                    Sense::hover(),
                );
                ui.painter().rect_filled(badge_rect, 4.0, badge_color);
                ui.painter().text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    self.bracket_type.label(),
                    egui::FontId::proportional(11.0),
                    self.ctx.color(&semantic::text::ON_ACCENT),
                );

                ui.label(
                    RichText::new(format!("{} frames", self.frames.len()))
                        .size(design_tokens::primitive::font_size::SM)
                        .color(self.ctx.color(&semantic::text::SECONDARY)),
                );
            });

            ui.add_space(self.ctx.spacing("2"));

            // Frame strip
            ui.horizontal(|ui| {
                let mut strip_response = ui.response();

                for frame in self.frames {
                    let frame_response = self.show_frame(ui, frame);
                    let clicked = frame_response.clicked();
                    strip_response = strip_response.union(frame_response);

                    if clicked {
                        if let Some(callback) = &self.on_select {
                            callback(frame.index);
                        }
                    }
                }

                strip_response
            })
            .response
        })
        .response
    }

    fn show_frame(&self, ui: &mut Ui, frame: &BracketFrame) -> Response {
        let size = 44.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(size, size), Sense::click());
        let painter = ui.painter_at(rect);

        let is_selected = self.selected == Some(frame.index);

        let (bg, border) = match frame.status {
            FrameStatus::Pending => (
                self.ctx.color(&semantic::capture::BRACKET_PENDING),
                self.ctx.color(&semantic::border::DEFAULT),
            ),
            FrameStatus::Active => (
                self.ctx.color(&semantic::capture::BRACKET_ACTIVE),
                self.ctx.color(&semantic::accent::DEFAULT),
            ),
            FrameStatus::Complete => (
                self.ctx.color(&semantic::capture::BRACKET_COMPLETE),
                self.ctx.color(&semantic::feedback::SUCCESS),
            ),
            FrameStatus::Failed => (
                self.ctx.color(&semantic::feedback::DANGER_SUBTLE),
                self.ctx.color(&semantic::feedback::DANGER),
            ),
        };

        let bg = if is_selected {
            bg.linear_multiply(1.2)
        } else {
            bg.linear_multiply(0.3)
        };

        let border_width = if is_selected { 2.0_f32 } else { 1.0_f32 };

        painter.rect_filled(rect, 8.0, bg);
        painter.rect_stroke(rect, 8.0, egui::Stroke::new(border_width, border), egui::StrokeKind::Inside);

        // Frame index
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{}", frame.index + 1),
            egui::FontId::proportional(14.0),
            self.ctx.color(&semantic::text::PRIMARY),
        );

        // EV offset or focus distance label
        let detail = if let Some(fd) = frame.focus_distance {
            format!("{:.2}m", fd)
        } else if frame.ev_offset != 0.0 {
            format!("{:+.0}", frame.ev_offset)
        } else {
            "0".to_string()
        };

        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - 8.0),
            egui::Align2::CENTER_CENTER,
            detail,
            egui::FontId::proportional(9.0),
            self.ctx.color(&semantic::text::SECONDARY),
        );

        response
    }
}

/// A compact bracket configuration summary.
pub struct BracketSummary<'a> {
    ctx: &'a ComponentContext<'a>,
    bracket_type: BracketType,
    frame_count: usize,
    ev_step: f32,
}

impl<'a> BracketSummary<'a> {
    pub fn new(
        ctx: &'a ComponentContext<'a>,
        bracket_type: BracketType,
        frame_count: usize,
    ) -> Self {
        Self {
            ctx,
            bracket_type,
            frame_count,
            ev_step: 2.0,
        }
    }

    pub fn ev_step(mut self, step: f32) -> Self {
        self.ev_step = step;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        ui.horizontal(|ui| {
            let badge_color = self.ctx.color(self.bracket_type.badge_token());
            ui.label(
                RichText::new(self.bracket_type.label())
                    .strong()
                    .color(badge_color),
            );
            ui.label(self.ctx.caption(format!(
                "{} frames @ {:+.0} EV step",
                self.frame_count, self.ev_step
            )));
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
    fn test_bracket_type_labels() {
        assert_eq!(BracketType::Exposure.label(), "HDR");
        assert_eq!(BracketType::Focus.label(), "Focus");
        assert_eq!(BracketType::Burst.label(), "Burst");
        assert_eq!(BracketType::Night.label(), "Night");
    }

    #[test]
    fn test_bracket_frame_exposure() {
        let frame = BracketFrame::exposure(0, -2.0);
        assert_eq!(frame.index, 0);
        assert_eq!(frame.ev_offset, -2.0);
        assert!(frame.focus_distance.is_none());
        assert_eq!(frame.status, FrameStatus::Pending);
    }

    #[test]
    fn test_bracket_frame_focus() {
        let frame = BracketFrame::focus(1, 0.5);
        assert_eq!(frame.index, 1);
        assert_eq!(frame.focus_distance, Some(0.5));
    }

    #[test]
    fn test_bracket_selector_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let frames = vec![
            BracketFrame::exposure(0, -2.0),
            BracketFrame::exposure(1, 0.0),
            BracketFrame::exposure(2, 2.0),
        ];

        let selector = BracketSelector::new(&ctx, BracketType::Exposure, &frames)
            .selected(1);

        assert_eq!(selector.selected, Some(1));
        assert_eq!(selector.frames.len(), 3);
    }
}
