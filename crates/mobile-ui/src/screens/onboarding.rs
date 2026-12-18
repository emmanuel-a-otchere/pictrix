//! S0: Onboarding screen — first-launch experience.

use crate::app::MobileApp;
use app_shell::NavAction;
use design_components::button::{ButtonVariant, ThemedButton};
use design_tokens::semantic;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {
    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.15);

                ui.label(cc.heading("Pictrix"));
                ui.add_space(cc.spacing("2"));
                ui.label(cc.body("Professional RAW photography\nwith computational stacking"));
                ui.add_space(cc.spacing("10"));

                ui.label(cc.caption("Capture and merge:"));
                ui.add_space(cc.spacing("2"));
                ui.label(cc.body("• HDR — multi-exposure bracketing"));
                ui.label(cc.body("• Focus Stacking — multi-focal length"));
                ui.label(cc.body("• Panorama — seamless stitching"));
                ui.label(cc.body("• Night Mode — handheld long exposure"));
                ui.add_space(cc.spacing("10"));

                let btn = ThemedButton::new(cc, "Get Started")
                    .variant(ButtonVariant::Primary)
                    .full_width(true);
                if btn.show(ui).clicked() {
                    app.nav.complete_onboarding();
                    app.navigate(NavAction::SwitchTab(app_shell::Tab::Library));
                }
            });
        });
}
