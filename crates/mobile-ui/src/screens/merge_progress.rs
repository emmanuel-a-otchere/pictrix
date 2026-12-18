//! S7: Merge progress screen — real-time stacking progress.

use crate::app::MobileApp;
use app_shell::{NavAction, Route, RouteArgs};
use design_components::button::{ButtonVariant, ThemedButton};
use design_components::stacking::{StackProgressView, StackStatus};
use design_tokens::semantic;
use mobile_app::state::MergeJobStatus;

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {
    let tokens = app.tokens.clone();
    let cc = design_components::ComponentContext::new(tokens.as_ref());
    // Find the active job from route args
    let job_id = app.nav.current().and_then(|e| e.args.job_id.clone());

    let job = job_id
        .as_ref()
        .and_then(|id| app.state.merge.jobs.iter().find(|j| &j.id == id))
        .cloned();

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(cc.color(&semantic::surface::BACKGROUND)))
        .show(ctx, |ui| {
            let cc_owner = design_components::ComponentContext::new(tokens.as_ref());
            let cc = &cc_owner;
            ui.horizontal(|ui| {
                if ThemedButton::new(cc, "← Back").show(ui).clicked() {
                    app.navigate(NavAction::Pop);
                }
                ui.add_space(cc.spacing("3"));
                ui.label(cc.heading("Merge Progress"));
            });
            ui.add_space(cc.spacing("6"));

            if let Some(job) = job {
                ui.vertical_centered(|ui| {
                    let status = match job.status {
                        MergeJobStatus::Queued => StackStatus::Idle,
                        MergeJobStatus::Running => StackStatus::Merging,
                        MergeJobStatus::Complete => StackStatus::Complete,
                        MergeJobStatus::Failed => StackStatus::Failed,
                        MergeJobStatus::Cancelled => StackStatus::Idle,
                    };

                    StackProgressView::new(cc, status)
                        .progress(job.progress)
                        .show(ui);
                    ui.add_space(cc.spacing("4"));

                    ui.label(cc.heading(format!("{:?} Merge", job.kind)));
                    ui.add_space(cc.spacing("2"));
                    ui.label(cc.body(&job.phase));
                    ui.add_space(cc.spacing("2"));

                    ui.add(
                        egui::ProgressBar::new(job.progress)
                            .show_percentage()
                            .desired_width(ui.available_width() * 0.8),
                    );
                    ui.add_space(cc.spacing("2"));
                    ui.label(cc.caption(format!("{} frames", job.frame_ids.len())));

                    ui.add_space(cc.spacing("6"));

                    match job.status {
                        MergeJobStatus::Running | MergeJobStatus::Queued => {
                            if ThemedButton::new(cc, "Cancel")
                                .full_width(true)
                                .show(ui)
                                .clicked()
                            {
                                app.state.merge.update_job(
                                    &job.id,
                                    MergeJobStatus::Cancelled,
                                    job.progress,
                                    "Cancelled",
                                );
                            }
                        }
                        MergeJobStatus::Complete => {
                            if let Some(ref rid) = job.result_photo_id {
                                let rid = rid.clone();
                                if ThemedButton::new(cc, "Open in Develop")
                                    .variant(ButtonVariant::Primary)
                                    .full_width(true)
                                    .show(ui)
                                    .clicked()
                                {
                                    app.state.develop.open_photo(rid.clone());
                                    app.navigate(NavAction::Push(
                                        Route::Develop,
                                        RouteArgs::new().with_photo_id(rid),
                                    ));
                                }
                            }
                            ui.add_space(cc.spacing("2"));
                            if ThemedButton::new(cc, "Done")
                                .full_width(true)
                                .show(ui)
                                .clicked()
                            {
                                app.navigate(NavAction::Pop);
                            }
                        }
                        MergeJobStatus::Failed => {
                            if let Some(ref err) = job.error_message {
                                ui.colored_label(cc.color(&semantic::feedback::DANGER), err);
                                ui.add_space(cc.spacing("2"));
                            }
                            if ThemedButton::new(cc, "Retry")
                                .variant(ButtonVariant::Primary)
                                .full_width(true)
                                .show(ui)
                                .clicked()
                            {
                                app.state.merge.update_job(
                                    &job.id,
                                    MergeJobStatus::Queued,
                                    0.0,
                                    "Retrying",
                                );
                            }
                        }
                        MergeJobStatus::Cancelled => {
                            if ThemedButton::new(cc, "Done")
                                .full_width(true)
                                .show(ui)
                                .clicked()
                            {
                                app.navigate(NavAction::Pop);
                            }
                        }
                    }
                });
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(cc.spacing("16"));
                    ui.label(cc.caption("Job not found."));
                    ui.add_space(cc.spacing("4"));
                    if ThemedButton::new(cc, "Go Back").show(ui).clicked() {
                        app.navigate(NavAction::Pop);
                    }
                });
            }
        });
}
