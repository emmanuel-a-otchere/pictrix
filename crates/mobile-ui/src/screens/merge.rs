//! S3: Merge tab — stacking job hub.

use crate::app::MobileApp;
use app_shell::{NavAction, Route, RouteArgs};
use design_components::button::{ButtonVariant, ThemedButton};
use design_components::card::ThemedCard;
use design_components::stacking::stack_progress::StackProgressRing;
use design_components::ComponentContext;
use design_tokens::semantic;
use mobile_app::state::{MergeJob, MergeJobStatus};
use mobile_core::pipeline::stack::StackKind;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            ui.horizontal(|ui| {
                ui.label(cc.heading("Merge"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ThemedButton::new(cc, "+ New Merge")
                        .variant(ButtonVariant::Primary)
                        .show(ui)
                        .clicked()
                    {
                        app.navigate(NavAction::PresentModal(
                            Route::MergeFramePicker,
                            RouteArgs::new(),
                        ));
                    }
                });
            });
            ui.add_space(cc.spacing("3"));

            // Pending frames banner
            if !app.state.merge.pending_frames.is_empty() {
                ThemedCard::new(cc).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(cc.body(format!(
                            "{} frames ready to merge",
                            app.state.merge.pending_frames.len()
                        )));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ThemedButton::new(cc, "Start Merge")
                                    .variant(ButtonVariant::Primary)
                                    .show(ui)
                                    .clicked()
                                {
                                    let job_id =
                                        format!("job-{}", app.state.merge.jobs.len());
                                    let kind = app
                                        .state
                                        .merge
                                        .detected_kind
                                        .unwrap_or(StackKind::Hdr);
                                    let frames = app.state.merge.pending_frames.clone();
                                    app.state.merge.add_job(MergeJob {
                                        id: job_id.clone(),
                                        kind,
                                        status: MergeJobStatus::Queued,
                                        progress: 0.0,
                                        phase: "Queued".to_string(),
                                        frame_ids: frames,
                                        result_photo_id: None,
                                        error_message: None,
                                        created_at_ms: 0,
                                    });
                                    app.state.merge.pending_frames.clear();
                                    app.navigate(NavAction::Push(
                                        Route::MergeProgress,
                                        RouteArgs::new().with_job_id(job_id),
                                    ));
                                }
                                if ThemedButton::new(cc, "Clear").show(ui).clicked() {
                                    app.state.merge.pending_frames.clear();
                                }
                            },
                        );
                    });
                });
                ui.add_space(cc.spacing("3"));
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                // Active jobs
                let active_ids: Vec<String> = app
                    .state
                    .merge
                    .active_jobs()
                    .iter()
                    .map(|j| j.id.clone())
                    .collect();
                if !active_ids.is_empty() {
                    ui.label(cc.heading("Active"));
                    ui.add_space(cc.spacing("2"));
                    for id in &active_ids {
                        if let Some(job) =
                            app.state.merge.jobs.iter().find(|j| &j.id == id).cloned()
                        {
                            render_job_card(app, ui, cc, &job);
                        }
                    }
                    ui.add_space(cc.spacing("4"));
                }

                // Completed jobs
                let completed_ids: Vec<String> = app
                    .state
                    .merge
                    .completed_jobs()
                    .iter()
                    .rev()
                    .take(10)
                    .map(|j| j.id.clone())
                    .collect();
                if !completed_ids.is_empty() {
                    ui.label(cc.heading("Recent"));
                    ui.add_space(cc.spacing("2"));
                    for id in &completed_ids {
                        if let Some(job) =
                            app.state.merge.jobs.iter().find(|j| &j.id == id).cloned()
                        {
                            render_job_card(app, ui, cc, &job);
                        }
                    }
                }

                if app.state.merge.jobs.is_empty()
                    && app.state.merge.pending_frames.is_empty()
                {
                    ui.vertical_centered(|ui| {
                        ui.add_space(cc.spacing("16"));
                        ui.label(cc.caption(
                            "No merge jobs yet.\nSelect photos from Library or capture a bracket.",
                        ));
                    });
                }
            });
        });
}

fn render_job_card(
    app: &mut MobileApp,
    ui: &mut egui::Ui,
    cc: &ComponentContext,
    job: &MergeJob,
) {
    ThemedCard::new(cc).show(ui, |ui| {
        ui.horizontal(|ui| {
            StackProgressRing::new(cc, job.progress).size(48.0).show(ui);
            ui.add_space(cc.spacing("3"));

            ui.vertical(|ui| {
                ui.label(cc.body(format!("{:?} Merge", job.kind)));
                ui.label(cc.caption(format!(
                    "{} frames • {}",
                    job.frame_ids.len(),
                    job.phase
                )));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match job.status {
                    MergeJobStatus::Complete => {
                        if let Some(ref rid) = job.result_photo_id {
                            let rid = rid.clone();
                            if ThemedButton::new(cc, "Open").show(ui).clicked() {
                                app.state.develop.open_photo(rid.clone());
                                app.navigate(NavAction::Push(
                                    Route::Develop,
                                    RouteArgs::new().with_photo_id(rid),
                                ));
                            }
                        }
                    }
                    MergeJobStatus::Running | MergeJobStatus::Queued => {
                        let job_id = job.id.clone();
                        if ThemedButton::new(cc, "View").show(ui).clicked() {
                            app.navigate(NavAction::Push(
                                Route::MergeProgress,
                                RouteArgs::new().with_job_id(job_id),
                            ));
                        }
                    }
                    MergeJobStatus::Failed => {
                        ui.colored_label(cc.color(&semantic::feedback::DANGER), "Failed");
                    }
                    MergeJobStatus::Cancelled => {
                        ui.label(cc.caption("Cancelled"));
                    }
                }
            });
        });
    });
    ui.add_space(cc.spacing("2"));
}
