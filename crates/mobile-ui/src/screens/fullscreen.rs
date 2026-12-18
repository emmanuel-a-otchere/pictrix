//! S9: Full screen photo view (modal) — immersive photo viewing.

use crate::app::MobileApp;
use app_shell::NavAction;
use design_tokens::semantic;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            let available = ui.available_size();

            // Full-bleed image area
            let (rect, response) =
                ui.allocate_exact_size(available, egui::Sense::click_and_drag());

            ui.painter()
                .rect_filled(rect, 0.0, cc.color(&semantic::surface::BACKGROUND));
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Full Screen View",
                egui::FontId::proportional(20.0),
                cc.color(&semantic::text::SECONDARY),
            );

            // Tap to dismiss
            if response.clicked() {
                app.navigate(NavAction::DismissModal);
            }

            // Close button overlay
            let close_size = egui::vec2(44.0, 44.0);
            let close_rect = egui::Rect::from_min_size(
                rect.min + egui::vec2(cc.spacing("4"), cc.spacing("4")),
                close_size,
            );
            let close_response = ui.allocate_rect(close_rect, egui::Sense::click());
            ui.painter().circle_filled(
                close_rect.center(),
                close_size.x / 2.0,
                cc.color(&semantic::surface::OVERLAY),
            );
            ui.painter().text(
                close_rect.center(),
                egui::Align2::CENTER_CENTER,
                "✕",
                egui::FontId::proportional(18.0),
                cc.color(&semantic::text::PRIMARY),
            );
            if close_response.clicked() {
                app.navigate(NavAction::DismissModal);
            }

            // Photo info overlay at bottom
            if let Some(entry) = app.nav.modal_stack().last() {
                if let Some(ref pid) = entry.args.photo_id {
                    if let Some(photo) = app.state.library.get_photo(pid) {
                        let info_text = format!(
                            "{}  •  {}×{}  •  {}",
                            photo.name, photo.width, photo.height, photo.format
                        );
                        let info_size = egui::vec2(rect.width(), 40.0);
                        let info_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.min.x, rect.max.y - info_size.y),
                            info_size,
                        );
                        ui.painter().rect_filled(
                            info_rect,
                            0.0,
                            cc.color(&semantic::surface::OVERLAY),
                        );
                        ui.painter().text(
                            info_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            &info_text,
                            egui::FontId::proportional(12.0),
                            cc.color(&semantic::text::PRIMARY),
                        );
                    }
                }
            }
        });
}
