//! S1: Library tab — photo grid, import, multi-select.

use crate::app::MobileApp;
use app_shell::{NavAction, Tab};
use design_components::button::{ButtonVariant, ThemedButton};
use design_components::card::ThemedCard;
use design_tokens::semantic;
use mobile_app::state::LibraryFilter;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {
    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            // Header
            ui.horizontal(|ui| {
                ui.label(cc.heading("Library"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ThemedButton::new(cc, "Import").show(ui).clicked() {
                        // Platform import would be triggered here
                    }
                });
            });
            ui.add_space(cc.spacing("2"));

            // Filter chips
            ui.horizontal_wrapped(|ui| {
                let filters = [
                    LibraryFilter::All,
                    LibraryFilter::Raw,
                    LibraryFilter::Edited,
                    LibraryFilter::Favorites,
                    LibraryFilter::Hdr,
                    LibraryFilter::FocusStack,
                    LibraryFilter::Panorama,
                ];
                for filter in filters {
                    let selected = app.state.library.filter == filter;
                    let label = filter.label();
                    let btn = if selected {
                        ThemedButton::new(cc, label).variant(ButtonVariant::Primary)
                    } else {
                        ThemedButton::new(cc, label)
                    };
                    if btn.show(ui).clicked() {
                        app.state.library.filter = filter;
                    }
                }
            });
            ui.add_space(cc.spacing("3"));

            // Selection action bar
            if !app.state.library.selection.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(cc.caption(format!("{} selected", app.state.library.selection.len())));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ThemedButton::new(cc, "Merge")
                            .variant(ButtonVariant::Primary)
                            .show(ui)
                            .clicked()
                        {
                            let ids = app.state.library.selection.clone();
                            app.state.merge.pending_frames = ids;
                            app.navigate(NavAction::SwitchTab(Tab::Merge));
                        }
                        if ThemedButton::new(cc, "Clear").show(ui).clicked() {
                            app.state.library.clear_selection();
                        }
                    });
                });
                ui.add_space(cc.spacing("2"));
            }

            // Photo grid
            egui::ScrollArea::vertical().show(ui, |ui| {
                let photos: Vec<(
                    String,
                    String,
                    Option<mobile_core::pipeline::stack::StackKind>,
                    bool,
                )> = app
                    .state
                    .library
                    .visible_photos()
                    .iter()
                    .map(|p| {
                        (
                            p.id.clone(),
                            p.name.clone(),
                            p.stack_kind,
                            app.state.library.selection.contains(&p.id),
                        )
                    })
                    .collect();

                if photos.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(cc.spacing("16"));
                        ui.label(cc.caption("No photos yet. Tap Import to get started."));
                    });
                    return;
                }

                let col_width = 120.0;
                let available = ui.available_width();
                let cols = (available / col_width).max(1.0) as usize;

                egui::Grid::new("photo_grid")
                    .num_columns(cols)
                    .spacing(egui::vec2(cc.spacing("2"), cc.spacing("2")))
                    .show(ui, |ui| {
                        for (i, (photo_id, photo_name, stack_kind, selected)) in
                            photos.iter().enumerate()
                        {
                            let photo_id = photo_id.clone();
                            let photo_name = photo_name.clone();
                            let stack_kind = *stack_kind;
                            let selected = *selected;

                            ThemedCard::new(cc).show(ui, |ui| {
                                ui.set_width(col_width - cc.spacing("4"));
                                ui.vertical_centered(|ui| {
                                    let thumb_size = col_width - 24.0;
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(thumb_size, thumb_size - 24.0),
                                        egui::Sense::click(),
                                    );
                                    let fill = if selected {
                                        cc.color(&semantic::interactive::SELECTED)
                                    } else {
                                        cc.color(&semantic::surface::CARD)
                                    };
                                    ui.painter().rect_filled(
                                        rect,
                                        cc.corner_radius(cc.card_radius()),
                                        fill,
                                    );

                                    if response.clicked() {
                                        app.state.library.toggle_selection(&photo_id);
                                    }

                                    ui.label(cc.caption(&photo_name));
                                    if let Some(kind) = stack_kind {
                                        ui.label(cc.caption(format!("{:?}", kind)));
                                    }
                                });
                            });

                            if (i + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        });
}
