//! S6: Merge frame picker (modal) — select and order frames for stacking.

use crate::app::MobileApp;
use app_shell::{NavAction, Tab};
use design_components::button::{ButtonVariant, ThemedButton};
use design_tokens::semantic;
use mobile_app::state::LibraryPhoto;
use mobile_core::pipeline::stack::StackKind;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::Window::new("Select Frames")
        .collapsible(false)
        .resizable(true)
        .default_width(400.0)
        .default_height(500.0)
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
            ui.label(cc.caption(
                "Select 2+ photos to merge. The stack type is auto-detected.",
            ));
            ui.add_space(cc.spacing("3"));

            // Stack kind detection preview
            let selected: Vec<&LibraryPhoto> = app
                .state
                .library
                .photos
                .iter()
                .filter(|p| app.state.library.selection.contains(&p.id))
                .collect();

            if selected.len() >= 2 {
                let detected = detect_stack_kind(&selected);
                ui.horizontal(|ui| {
                    ui.label(cc.body("Detected:"));
                    ui.label(cc.styled_text(
                        format!("{:?}", detected),
                        design_tokens::primitive::font_size::MD,
                        &semantic::accent::DEFAULT,
                    ));
                });
                app.state.merge.detected_kind = Some(detected);
                ui.add_space(cc.spacing("2"));
            }

            ui.separator();
            ui.add_space(cc.spacing("2"));

            // Photo list with checkboxes
            egui::ScrollArea::vertical().show(ui, |ui| {
                let photos: Vec<(String, String, String, Option<StackKind>, bool)> = app
                    .state
                    .library
                    .photos
                    .iter()
                    .map(|p| {
                        (
                            p.id.clone(),
                            p.name.clone(),
                            p.format.clone(),
                            p.stack_kind,
                            app.state.library.selection.contains(&p.id),
                        )
                    })
                    .collect();

                for (photo_id, photo_name, photo_format, stack_kind, is_selected) in photos {
                    let mut selected = is_selected;
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut selected, "").changed() {
                            app.state.library.toggle_selection(&photo_id);
                        }
                        ui.label(cc.body(&photo_name));
                        if let Some(kind) = stack_kind {
                            ui.label(cc.caption(format!("{:?}", kind)));
                        }
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.label(cc.caption(&photo_format));
                            },
                        );
                    });
                }
            });

            ui.add_space(cc.spacing("3"));
            ui.separator();
            ui.add_space(cc.spacing("2"));

            // Action buttons
            let count = app.state.library.selection.len();
            ui.horizontal(|ui| {
                ui.label(cc.caption(format!("{} selected", count)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ThemedButton::new(cc, "Merge")
                        .variant(ButtonVariant::Primary)
                        .enabled(count >= 2)
                        .show(ui)
                        .clicked()
                    {
                        app.state.merge.pending_frames =
                            app.state.library.selection.clone();
                        app.state.library.clear_selection();
                        app.navigate(NavAction::DismissModal);
                        app.navigate(NavAction::SwitchTab(Tab::Merge));
                    }
                    if ThemedButton::new(cc, "Cancel").show(ui).clicked() {
                        app.navigate(NavAction::DismissModal);
                    }
                });
            });
        });
}

/// Auto-detect stack kind from selected photos.
fn detect_stack_kind(photos: &[&LibraryPhoto]) -> StackKind {
    // If any photo already has a stack kind, prefer the majority
    let mut kind_counts: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for photo in photos {
        if let Some(kind) = photo.stack_kind {
            *kind_counts.entry(format!("{:?}", kind)).or_insert(0) += 1;
        }
    }

    if let Some((kind_str, _)) = kind_counts.iter().max_by_key(|(_, count)| *count) {
        return match kind_str.as_str() {
            "Hdr" => StackKind::Hdr,
            "Focus" => StackKind::Focus,
            "Panorama" => StackKind::Panorama,
            "Burst" => StackKind::Burst,
            "Night" => StackKind::Night,
            _ => StackKind::Hdr,
        };
    }

    // Default: if 3+ photos, assume HDR bracket; otherwise focus stack
    if photos.len() >= 3 {
        StackKind::Hdr
    } else {
        StackKind::Focus
    }
}
