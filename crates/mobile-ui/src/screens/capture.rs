//! S2: Capture tab — camera preview and capture modes.

use crate::app::MobileApp;
use app_shell::{NavAction, Tab};
use design_components::button::{ButtonVariant, ThemedButton};
use design_tokens::semantic;
use mobile_app::state::CaptureMode;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            // Mode selector
            ui.horizontal_wrapped(|ui| {
                ui.label(cc.body("Mode:"));
                ui.add_space(cc.spacing("2"));
                let modes = [
                    CaptureMode::Photo,
                    CaptureMode::Hdr,
                    CaptureMode::Panorama,
                    CaptureMode::Focus,
                    CaptureMode::Burst,
                    CaptureMode::Night,
                ];
                for mode in modes {
                    let selected = app.state.capture.mode == mode;
                    let btn = if selected {
                        ThemedButton::new(cc, mode.label()).variant(ButtonVariant::Primary)
                    } else {
                        ThemedButton::new(cc, mode.label())
                    };
                    if btn.show(ui).clicked() {
                        app.state.capture.mode = mode;
                    }
                }
            });
            ui.add_space(cc.spacing("4"));

            // Camera preview area
            let preview_height = ui.available_height() * 0.5;
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), preview_height),
                egui::Sense::hover(),
            );
            ui.painter().rect_filled(
                rect,
                cc.corner_radius(cc.card_radius()),
                cc.color(&semantic::surface::CARD),
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Camera Preview",
                egui::FontId::proportional(16.0),
                cc.color(&semantic::text::SECONDARY),
            );

            ui.add_space(cc.spacing("4"));

            // Capture session info
            if app.state.capture.session_active {
                let progress = app.state.capture.progress();
                ui.label(cc.body(format!(
                    "Capturing: {}/{}",
                    app.state.capture.frames_captured, app.state.capture.target_frames
                )));
                ui.add(egui::ProgressBar::new(progress).show_percentage());
                ui.add_space(cc.spacing("2"));

                if app.state.capture.is_complete() {
                    if ThemedButton::new(cc, "Merge Captured Frames")
                        .variant(ButtonVariant::Primary)
                        .full_width(true)
                        .show(ui)
                        .clicked()
                    {
                        app.state.merge.pending_frames =
                            app.state.capture.session_frame_ids.clone();
                        app.state.capture.end_session();
                        app.navigate(NavAction::SwitchTab(Tab::Merge));
                    }
                }
            }

            ui.add_space(cc.spacing("4"));

            // Capture button
            ui.vertical_centered(|ui| {
                let label = if app.state.capture.session_active {
                    "Capturing..."
                } else {
                    match app.state.capture.mode {
                        CaptureMode::Photo => "Capture",
                        CaptureMode::Hdr => "Start HDR Bracket",
                        CaptureMode::Panorama => "Start Panorama",
                        CaptureMode::Focus => "Start Focus Stack",
                        CaptureMode::Burst => "Start Burst",
                        CaptureMode::Night => "Start Night Capture",
                    }
                };

                let btn = ThemedButton::new(cc, label)
                    .variant(ButtonVariant::Primary)
                    .full_width(true)
                    .enabled(!app.state.capture.session_active);
                if btn.show(ui).clicked() {
                    let target = match app.state.capture.mode {
                        CaptureMode::Photo => 1,
                        CaptureMode::Hdr => app.state.settings.hdr_bracket_count,
                        CaptureMode::Panorama => 0, // Manual stop
                        CaptureMode::Focus => 5,
                        CaptureMode::Burst => 10,
                        CaptureMode::Night => 1,
                    };
                    let mode = app.state.capture.mode;
                    app.state.capture.start_session(mode, target);
                }
            });

            // Error display
            if let Some(ref err) = app.state.capture.last_error {
                ui.add_space(cc.spacing("2"));
                ui.colored_label(cc.color(&semantic::feedback::DANGER), err);
            }
        });
}
