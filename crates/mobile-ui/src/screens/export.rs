//! S5: Export dialog (modal) — format, quality, and share.

use crate::app::MobileApp;
use app_shell::NavAction;
use design_components::button::{ButtonVariant, ThemedButton};
use design_components::slider::ThemedSlider;
use design_tokens::semantic;
use mobile_app::state::ExportFormat;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {
    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::Window::new("Export")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .frame(
            egui::Frame::NONE
                .fill(cc.color(&semantic::surface::DIALOG))
                .corner_radius(cc.corner_radius(cc.card_radius()))
                .inner_margin(cc.spacing("5") as i8),
        )
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            ui.set_width(320.0);

            // Format selector
            ui.label(cc.body("Format"));
            ui.add_space(cc.spacing("1"));
            ui.horizontal_wrapped(|ui| {
                let formats = [
                    ExportFormat::Jpeg,
                    ExportFormat::Png,
                    ExportFormat::Tiff,
                    ExportFormat::Heif,
                ];
                for fmt in formats {
                    let selected = app.state.export.format == fmt;
                    let btn = if selected {
                        ThemedButton::new(cc, fmt.label()).variant(ButtonVariant::Primary)
                    } else {
                        ThemedButton::new(cc, fmt.label())
                    };
                    if btn.show(ui).clicked() {
                        app.state.export.format = fmt;
                    }
                }
            });
            ui.add_space(cc.spacing("3"));

            // Quality slider (for lossy formats)
            if matches!(
                app.state.export.format,
                ExportFormat::Jpeg | ExportFormat::Heif
            ) {
                ui.label(cc.body("Quality"));
                let mut quality = app.state.export.quality as f32;
                if ThemedSlider::new(cc, &mut quality, 1.0..=100.0)
                    .suffix("%")
                    .show_value(true)
                    .show(ui)
                    .changed()
                {
                    app.state.export.quality = quality as u8;
                }
                ui.add_space(cc.spacing("3"));
            }

            // Scale slider
            ui.label(cc.body("Resolution"));
            let mut scale = app.state.export.scale * 100.0;
            if ThemedSlider::new(cc, &mut scale, 25.0..=100.0)
                .suffix("%")
                .step(25.0)
                .show_value(true)
                .show(ui)
                .changed()
            {
                app.state.export.scale = scale / 100.0;
            }
            ui.add_space(cc.spacing("4"));

            // Export progress
            if app.state.export.exporting {
                ui.add(egui::ProgressBar::new(app.state.export.progress).show_percentage());
                ui.add_space(cc.spacing("3"));
            }

            // Error
            if let Some(ref err) = app.state.export.last_error {
                ui.colored_label(cc.color(&semantic::feedback::DANGER), err);
                ui.add_space(cc.spacing("2"));
            }

            // Buttons
            ui.horizontal(|ui| {
                if ThemedButton::new(cc, "Cancel").show(ui).clicked() {
                    app.navigate(NavAction::DismissModal);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if app.state.export.exporting {
                        "Exporting..."
                    } else {
                        "Export"
                    };
                    if ThemedButton::new(cc, label)
                        .variant(ButtonVariant::Primary)
                        .enabled(!app.state.export.exporting)
                        .show(ui)
                        .clicked()
                    {
                        app.state.export.complete_export();
                        app.navigate(NavAction::DismissModal);
                    }
                });
            });
        });
}
