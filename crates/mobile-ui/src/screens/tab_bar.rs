//! Tab bar — bottom navigation between the four main tabs.

use crate::app::MobileApp;
use app_shell::{NavAction, Tab};
use design_tokens::semantic;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {
    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::TopBottomPanel::bottom("tab_bar")
        .frame(
            egui::Frame::NONE
                .fill(cc.color(&semantic::surface::PANEL))
                .inner_margin(egui::Margin::symmetric(
                    cc.spacing("2") as i8,
                    cc.spacing("1") as i8,
                )),
        )
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            ui.horizontal(|ui| {
                let tab_width = ui.available_width() / Tab::ALL.len() as f32;
                let active_tab = app.nav.active_tab();
                let merge_badge = app.state.merge.active_count();

                for tab in Tab::ALL {
                    let is_active = active_tab == tab;
                    let label = tab.label();
                    let badge_count = if tab == Tab::Merge { merge_badge } else { 0 };

                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(tab_width, cc.control_height()),
                        egui::Sense::click(),
                    );

                    if is_active {
                        ui.painter().rect_filled(
                            rect,
                            cc.corner_radius(cc.card_radius()),
                            cc.color(&semantic::interactive::SELECTED),
                        );
                    } else if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            cc.corner_radius(cc.card_radius()),
                            cc.color(&semantic::surface::INPUT_HOVER),
                        );
                    }

                    let text_color = if is_active {
                        cc.color(&semantic::accent::DEFAULT)
                    } else {
                        cc.color(&semantic::text::SECONDARY)
                    };

                    let display_label = if badge_count > 0 {
                        format!("{} ({})", label, badge_count)
                    } else {
                        label.to_string()
                    };

                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        &display_label,
                        egui::FontId::proportional(12.0),
                        text_color,
                    );

                    if response.clicked() {
                        app.navigate(NavAction::SwitchTab(tab));
                    }
                }
            });
        });
}
