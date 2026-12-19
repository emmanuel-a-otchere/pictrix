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

pub fn render(app: &mut MobileApp, ctx: &egui::Context) {
    let tokens = app.tokens.clone();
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

            if let Some(error) = app.state.merge.last_error.clone() {
                ui.colored_label(cc.color(&semantic::feedback::DANGER), error);
                ui.add_space(cc.spacing("2"));
            }

            // Pending frames banner
            if !app.state.merge.pending_frames.is_empty() {
                ThemedCard::new(cc).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(cc.caption("Stack type"));
                        for kind in StackKind::ALL {
                            let selected = app.state.merge.detected_kind == Some(kind);
                            let button = if selected {
                                ThemedButton::new(cc, kind.label()).variant(ButtonVariant::Primary)
                            } else {
                                ThemedButton::new(cc, kind.label())
                            };
                            if button.show(ui).clicked() {
                                app.state.merge.detected_kind = Some(kind);
                            }
                        }
                    });
                    ui.add_space(cc.spacing("2"));
                    ui.horizontal(|ui| {
                        ui.label(cc.body(format!(
                            "{} frames ready to merge",
                            app.state.merge.pending_frames.len()
                        )));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ThemedButton::new(cc, "Start Merge")
                                .variant(ButtonVariant::Primary)
                                .show(ui)
                                .clicked()
                            {
                                let job_id = format!("job-{}", app.state.merge.jobs.len());
                                let kind = app.state.merge.detected_kind.unwrap_or(StackKind::Hdr);
                                let frame_ids = app.state.merge.pending_frames.clone();

                                app.state.merge.last_error = None;
                                let frames_data =
                                    match load_stack_frames(&app.state, &frame_ids, kind) {
                                        Ok(frames) => frames,
                                        Err(error) => {
                                            app.state.merge.last_error = Some(error);
                                            return;
                                        }
                                    };

                                app.state.merge.add_job(MergeJob {
                                    id: job_id.clone(),
                                    kind,
                                    status: MergeJobStatus::Queued,
                                    progress: 0.0,
                                    phase: "Queued".to_string(),
                                    frame_ids,
                                    result_photo_id: None,
                                    error_message: None,
                                    created_at_ms: 0,
                                });
                                app.state.merge.pending_frames.clear();

                                // Execute the merge in the background
                                app.execute_merge_job(&job_id, frames_data);

                                app.navigate(NavAction::Push(
                                    Route::MergeProgress,
                                    RouteArgs::new().with_job_id(job_id),
                                ));
                            }
                            if ThemedButton::new(cc, "Clear").show(ui).clicked() {
                                app.state.merge.pending_frames.clear();
                            }
                        });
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

                if app.state.merge.jobs.is_empty() && app.state.merge.pending_frames.is_empty() {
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

fn render_job_card(app: &mut MobileApp, ui: &mut egui::Ui, cc: &ComponentContext, job: &MergeJob) {
    ThemedCard::new(cc).show(ui, |ui| {
        ui.horizontal(|ui| {
            StackProgressRing::new(cc, job.progress).size(48.0).show(ui);
            ui.add_space(cc.spacing("3"));

            ui.vertical(|ui| {
                ui.label(cc.body(format!("{:?} Merge", job.kind)));
                ui.label(cc.caption(format!("{} frames • {}", job.frame_ids.len(), job.phase)));
            });

            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| match job.status {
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
                },
            );
        });
    });
    ui.add_space(cc.spacing("2"));
}

fn load_stack_frames(
    state: &mobile_app::state::AppState,
    frame_ids: &[String],
    kind: StackKind,
) -> Result<Vec<mobile_core::pipeline::stack::StackFrame>, String> {
    use mobile_core::pipeline::raw_loader::is_raw_extension;
    use mobile_core::pipeline::stack::StackFrame;
    use mobile_core::raster::{RasterImage, RasterSourceKind};
    use std::path::Path;

    let mut frames = Vec::with_capacity(frame_ids.len());
    for id in frame_ids {
        let photo = state
            .library
            .get_photo(id)
            .ok_or_else(|| format!("Photo {id} is no longer in the library"))?;
        let image = RasterImage::from_path(Path::new(&photo.path), 512)
            .map_err(|error| format!("Could not decode {}: {error}", photo.name))?;
        let source_kind = if is_raw_extension(Path::new(&photo.path)) {
            RasterSourceKind::Raw
        } else {
            image.source_kind
        };
        let metadata = photo.capture_metadata.as_ref();
        let exposure = match kind {
            StackKind::Hdr => Some(
                exposure_from_metadata(metadata)
                    .ok_or_else(|| format!("{} is missing valid exposure metadata", photo.name))?,
            ),
            StackKind::Night => exposure_from_metadata(metadata),
            _ => None,
        };
        let focus_distance = match kind {
            StackKind::Focus => metadata.and_then(|metadata| {
                (metadata.focus_distance_m.is_finite() && metadata.focus_distance_m > 0.0)
                    .then_some(metadata.focus_distance_m)
            }),
            _ => None,
        };
        frames.push(StackFrame {
            id: id.clone(),
            data: image.data,
            width: image.width,
            height: image.height,
            exposure,
            focus_distance,
            timestamp_ms: photo.timestamp_ms,
            source_kind,
        });
    }
    Ok(frames)
}

fn exposure_from_metadata(
    metadata: Option<&mobile_app::platform::FrameMetadata>,
) -> Option<mobile_core::pipeline::stack::FrameExposure> {
    let metadata = metadata?;
    if !metadata.shutter_seconds.is_finite()
        || !metadata.iso.is_finite()
        || !metadata.aperture.is_finite()
        || metadata.shutter_seconds <= 0.0
        || metadata.iso <= 0.0
        || metadata.aperture <= 0.0
    {
        return None;
    }
    Some(mobile_core::pipeline::stack::FrameExposure {
        shutter_seconds: metadata.shutter_seconds,
        iso: metadata.iso,
        aperture: metadata.aperture,
        ev_compensation: metadata.ev_compensation,
    })
}
