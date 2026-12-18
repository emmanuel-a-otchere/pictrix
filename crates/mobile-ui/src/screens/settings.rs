//! S8: Settings tab — appearance, capture, processing, storage.

use crate::app::MobileApp;
use design_components::card::ThemedCard;
use design_components::slider::ThemedSlider;
use design_components::toggle::ThemedToggle;
use design_components::ComponentContext;
use design_tokens::semantic;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            ui.label(cc.heading("Settings"));
            ui.add_space(cc.spacing("4"));

            egui::ScrollArea::vertical().show(ui, |ui| {
                // Appearance
                section_header(ui, cc, "Appearance");
                ThemedCard::new(cc).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(cc.body("Follow system theme"));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let mut val = app.state.settings.follow_system_theme;
                                if ThemedToggle::new(cc, &mut val).show(ui).changed() {
                                    app.state.settings.follow_system_theme = val;
                                }
                            },
                        );
                    });
                    ui.add_space(cc.spacing("2"));
                    ui.horizontal(|ui| {
                        ui.label(cc.body("Theme"));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(cc.caption(&app.state.settings.theme_id));
                            },
                        );
                    });
                });
                ui.add_space(cc.spacing("4"));

                // Capture defaults
                section_header(ui, cc, "Capture");
                ThemedCard::new(cc).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(cc.body("HDR bracket count"));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let mut count =
                                    app.state.settings.hdr_bracket_count as f32;
                                if ThemedSlider::new(cc, &mut count, 3.0..=9.0)
                                    .step(2.0)
                                    .show(ui)
                                    .changed()
                                {
                                    app.state.settings.hdr_bracket_count = count as u32;
                                }
                            },
                        );
                    });
                    ui.add_space(cc.spacing("2"));
                    ui.horizontal(|ui| {
                        ui.label(cc.body("HDR EV step"));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let mut ev = app.state.settings.hdr_ev_step;
                                if ThemedSlider::new(cc, &mut ev, 0.5..=3.0)
                                    .step(0.5)
                                    .suffix(" EV")
                                    .show(ui)
                                    .changed()
                                {
                                    app.state.settings.hdr_ev_step = ev;
                                }
                            },
                        );
                    });
                });
                ui.add_space(cc.spacing("4"));

                // Processing
                section_header(ui, cc, "Processing");
                ThemedCard::new(cc).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(cc.body("GPU acceleration"));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let mut val = app.state.settings.gpu_enabled;
                                if ThemedToggle::new(cc, &mut val).show(ui).changed() {
                                    app.state.settings.gpu_enabled = val;
                                }
                            },
                        );
                    });
                    ui.add_space(cc.spacing("2"));
                    ui.horizontal(|ui| {
                        ui.label(cc.body("Haptic feedback"));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let mut val = app.state.settings.haptic_enabled;
                                if ThemedToggle::new(cc, &mut val).show(ui).changed() {
                                    app.state.settings.haptic_enabled = val;
                                }
                            },
                        );
                    });
                });
                ui.add_space(cc.spacing("4"));

                // Export defaults
                section_header(ui, cc, "Export");
                ThemedCard::new(cc).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(cc.body("Default quality"));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let mut q =
                                    app.state.settings.default_export_quality as f32;
                                if ThemedSlider::new(cc, &mut q, 1.0..=100.0)
                                    .suffix("%")
                                    .show(ui)
                                    .changed()
                                {
                                    app.state.settings.default_export_quality = q as u8;
                                }
                            },
                        );
                    });
                });
                ui.add_space(cc.spacing("4"));

                // About
                section_header(ui, cc, "About");
                ThemedCard::new(cc).show(ui, |ui| {
                    ui.label(cc.body("Pictrix"));
                    ui.label(cc.caption("Version 0.1.0"));
                    ui.label(cc.caption(
                        "Computational photography with focus on stacking.",
                    ));
                });
            });
        });
}

fn section_header(ui: &mut egui::Ui, cc: &ComponentContext, title: &str) {
    ui.label(cc.styled_text(
        title,
        design_tokens::primitive::font_size::SM,
        &semantic::text::SECONDARY,
    ));
    ui.add_space(cc.spacing("1"));
}
