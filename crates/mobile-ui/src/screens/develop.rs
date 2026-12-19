//! S4: Develop screen — photo editing with exposure, geometry, and tools.

use crate::app::MobileApp;
use app_shell::{NavAction, Route, RouteArgs};
use design_components::button::{ButtonVariant, ThemedButton};
use design_components::photo::exposure_slider::ExposureSlider;
use design_components::photo::histogram::HistogramView;
use design_components::slider::{BipolarSlider, ThemedSlider};
use design_components::ComponentContext;
use design_tokens::semantic;
use mobile_app::state::DevelopTool;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {
    let tokens = app.tokens.clone();
    let preview = app.develop_preview(ctx);
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            // Top toolbar
            ui.horizontal(|ui| {
                if ThemedButton::new(cc, "← Back").show(ui).clicked() {
                    app.navigate(NavAction::Pop);
                }
                ui.add_space(cc.spacing("3"));

                if let Some(ref pid) = app.state.develop.photo_id {
                    let name = app
                        .state
                        .library
                        .get_photo(pid)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "Photo".to_string());
                    ui.label(cc.body(&name));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ThemedButton::new(cc, "Export")
                        .variant(ButtonVariant::Primary)
                        .show(ui)
                        .clicked()
                    {
                        if let Some(ref pid) = app.state.develop.photo_id {
                            let pid = pid.clone();
                            app.state.export.start_export(pid.clone());
                            app.navigate(NavAction::PresentModal(
                                Route::Export,
                                RouteArgs::new().with_photo_id(pid),
                            ));
                        }
                    }
                    if ThemedButton::new(cc, "Redo")
                        .enabled(app.state.develop.can_redo())
                        .show(ui)
                        .clicked()
                    {
                        app.state.develop.redo();
                    }
                    if ThemedButton::new(cc, "Undo")
                        .enabled(app.state.develop.can_undo())
                        .show(ui)
                        .clicked()
                    {
                        app.state.develop.undo();
                    }
                });
            });
            ui.add_space(cc.spacing("2"));

            // Image preview area
            let preview_height = ui.available_height() * 0.45;
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), preview_height),
                egui::Sense::click(),
            );
            ui.painter().rect_filled(
                rect,
                cc.corner_radius(cc.card_radius()),
                cc.color(&semantic::surface::CARD),
            );
            match preview.as_ref() {
                Some(Ok(rendered)) => {
                    let image_size = egui::vec2(rendered.width as f32, rendered.height as f32);
                    let scale = (rect.width() / image_size.x)
                        .min(rect.height() / image_size.y)
                        .min(1.0);
                    let fitted = egui::Rect::from_center_size(rect.center(), image_size * scale);
                    ui.painter().image(
                        rendered.texture.id(),
                        fitted,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                Some(Err(error)) => {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("Unable to load image\n{}", error),
                        egui::FontId::proportional(14.0),
                        cc.color(&semantic::feedback::DANGER),
                    );
                }
                None => {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "No photo selected",
                        egui::FontId::proportional(16.0),
                        cc.color(&semantic::text::SECONDARY),
                    );
                }
            }

            // Tap to fullscreen
            if response.clicked() {
                if let Some(ref pid) = app.state.develop.photo_id {
                    let pid = pid.clone();
                    app.navigate(NavAction::PresentModal(
                        Route::FullScreen,
                        RouteArgs::new().with_photo_id(pid),
                    ));
                }
            }

            ui.add_space(cc.spacing("2"));

            // Histogram
            if app.state.develop.show_histogram {
                let hist_data = preview
                    .as_ref()
                    .and_then(|result| result.as_ref().ok())
                    .map(|rendered| rendered.histogram.clone())
                    .unwrap_or_default();
                HistogramView::new(cc, &hist_data)
                    .show_clipping(true)
                    .show(ui);
                ui.add_space(cc.spacing("2"));
            }

            // Tool selector
            ui.horizontal_wrapped(|ui| {
                let tools = [
                    DevelopTool::Adjust,
                    DevelopTool::Crop,
                    DevelopTool::Rotate,
                    DevelopTool::Mask,
                    DevelopTool::Healing,
                    DevelopTool::AiDenoise,
                ];
                for tool in tools {
                    let selected = app.state.develop.active_tool == tool;
                    let btn = if selected {
                        ThemedButton::new(cc, tool.label()).variant(ButtonVariant::Primary)
                    } else {
                        ThemedButton::new(cc, tool.label())
                    };
                    if btn.show(ui).clicked() {
                        app.state.develop.active_tool = tool;
                    }
                }
            });
            ui.add_space(cc.spacing("3"));

            // Tool panel
            egui::ScrollArea::vertical()
                .max_height(ui.available_height())
                .show(ui, |ui| match app.state.develop.active_tool {
                    DevelopTool::Adjust => render_adjust_panel(app, ui, cc),
                    DevelopTool::Crop => render_crop_panel(app, ui, cc),
                    DevelopTool::Rotate => render_rotate_panel(app, ui, cc),
                    _ => {
                        ui.label(cc.caption("This tool is coming soon."));
                    }
                });
        });
}

fn render_adjust_panel(app: &mut MobileApp, ui: &mut egui::Ui, cc: &ComponentContext) {
    let mut exposure = app.state.develop.exposure;
    let mut changed = false;
    let mut description = String::new();

    ui.label(cc.body("Exposure"));
    ui.add_space(cc.spacing("1"));

    let mut ev = exposure.exposure;
    if ExposureSlider::new(cc, &mut ev)
        .label("Exposure")
        .show(ui)
        .changed()
    {
        exposure.exposure = ev;
        changed = true;
        description = "Exposure".to_string();
    }

    let mut contrast = exposure.contrast;
    if BipolarSlider::new(cc, &mut contrast, "Contrast")
        .show(ui)
        .changed()
    {
        exposure.contrast = contrast;
        changed = true;
        description = "Contrast".to_string();
    }

    let mut highlights = exposure.highlights;
    if BipolarSlider::new(cc, &mut highlights, "Highlights")
        .show(ui)
        .changed()
    {
        exposure.highlights = highlights;
        changed = true;
        description = "Highlights".to_string();
    }

    let mut shadows = exposure.shadows;
    if BipolarSlider::new(cc, &mut shadows, "Shadows")
        .show(ui)
        .changed()
    {
        exposure.shadows = shadows;
        changed = true;
        description = "Shadows".to_string();
    }

    let mut whites = exposure.whites;
    if BipolarSlider::new(cc, &mut whites, "Whites")
        .show(ui)
        .changed()
    {
        exposure.whites = whites;
        changed = true;
        description = "Whites".to_string();
    }

    let mut blacks = exposure.blacks;
    if BipolarSlider::new(cc, &mut blacks, "Blacks")
        .show(ui)
        .changed()
    {
        exposure.blacks = blacks;
        changed = true;
        description = "Blacks".to_string();
    }

    ui.add_space(cc.spacing("3"));
    ui.label(cc.body("Color"));
    ui.add_space(cc.spacing("1"));

    let mut temp = exposure.white_balance.temperature;
    if ThemedSlider::new(cc, &mut temp, 2000.0..=12000.0)
        .label("Temperature")
        .suffix("K")
        .step(100.0)
        .show(ui)
        .changed()
    {
        exposure.white_balance.temperature = temp;
        changed = true;
        description = "Temperature".to_string();
    }

    let mut tint = exposure.white_balance.tint;
    if BipolarSlider::new(cc, &mut tint, "Tint").show(ui).changed() {
        exposure.white_balance.tint = tint;
        changed = true;
        description = "Tint".to_string();
    }

    let mut saturation = exposure.saturation;
    if BipolarSlider::new(cc, &mut saturation, "Saturation")
        .show(ui)
        .changed()
    {
        exposure.saturation = saturation;
        changed = true;
        description = "Saturation".to_string();
    }

    if changed {
        app.state
            .develop
            .apply_exposure_change(exposure, &description);
    }
}

fn render_crop_panel(app: &mut MobileApp, ui: &mut egui::Ui, cc: &ComponentContext) {
    ui.label(cc.body("Crop & Straighten"));
    ui.add_space(cc.spacing("2"));
    ui.label(cc.caption("Drag on the image to set crop bounds."));
    ui.add_space(cc.spacing("2"));

    if ThemedButton::new(cc, "Reset Crop").show(ui).clicked() {
        let geo = mobile_core::pipeline::geometry::GeometryTransform::identity();
        app.state.develop.apply_geometry_change(geo, "Reset Crop");
    }

    let aspects = ["Free", "1:1", "4:3", "3:2", "16:9"];
    ui.horizontal_wrapped(|ui| {
        for aspect in aspects {
            if ThemedButton::new(cc, aspect).show(ui).clicked() {
                // Would set aspect ratio lock
            }
        }
    });
}

fn render_rotate_panel(app: &mut MobileApp, ui: &mut egui::Ui, cc: &ComponentContext) {
    ui.label(cc.body("Rotate & Flip"));
    ui.add_space(cc.spacing("2"));

    ui.horizontal(|ui| {
        if ThemedButton::new(cc, "⟲ 90°").show(ui).clicked() {
            let mut geo = app.state.develop.geometry;
            geo.rotation.degrees = (geo.rotation.degrees - 90.0) % 360.0;
            app.state.develop.apply_geometry_change(geo, "Rotate Left");
        }
        if ThemedButton::new(cc, "⟳ 90°").show(ui).clicked() {
            let mut geo = app.state.develop.geometry;
            geo.rotation.degrees = (geo.rotation.degrees + 90.0) % 360.0;
            app.state.develop.apply_geometry_change(geo, "Rotate Right");
        }
    });
    ui.add_space(cc.spacing("2"));

    ui.horizontal(|ui| {
        if ThemedButton::new(cc, "Flip H").show(ui).clicked() {
            let mut geo = app.state.develop.geometry;
            geo.flip.horizontal = !geo.flip.horizontal;
            app.state
                .develop
                .apply_geometry_change(geo, "Flip Horizontal");
        }
        if ThemedButton::new(cc, "Flip V").show(ui).clicked() {
            let mut geo = app.state.develop.geometry;
            geo.flip.vertical = !geo.flip.vertical;
            app.state
                .develop
                .apply_geometry_change(geo, "Flip Vertical");
        }
    });
    ui.add_space(cc.spacing("2"));

    let mut angle = app.state.develop.geometry.rotation.degrees;
    if ThemedSlider::new(cc, &mut angle, -180.0..=180.0)
        .label("Fine angle")
        .suffix("°")
        .step(0.1)
        .show(ui)
        .changed()
    {
        let mut geo = app.state.develop.geometry;
        geo.rotation.degrees = angle;
        app.state
            .develop
            .apply_geometry_change(geo, "Fine Rotation");
    }
}
