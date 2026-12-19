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

                                // Load frame data from library photos
                                let frames_data = load_stack_frames(&app.state, &frame_ids, kind);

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

/// Load StackFrame data from library photos.
///
/// Attempts to decode the actual image file from the photo's path.
/// Falls back to synthetic gradient data if the file cannot be loaded.
fn load_stack_frames(
    state: &mobile_app::state::AppState,
    frame_ids: &[String],
    kind: StackKind,
) -> Vec<mobile_core::pipeline::stack::StackFrame> {
    use mobile_core::pipeline::stack::{FrameExposure, StackFrame};

    frame_ids
        .iter()
        .enumerate()
        .filter_map(|(i, id)| {
            let photo = state.library.get_photo(id)?;

            let ev_offset = match kind {
                StackKind::Hdr => (i as f32 - frame_ids.len() as f32 / 2.0) * 2.0,
                _ => 0.0,
            };
            let focus_dist = match kind {
                StackKind::Focus => Some(0.5 + i as f32 * 0.5),
                _ => None,
            };

            let exposure = match kind {
                StackKind::Hdr | StackKind::Night => Some(FrameExposure {
                    shutter_seconds: 1.0 / 125.0,
                    iso: 100.0 + i as f32 * 50.0,
                    aperture: 1.8,
                    ev_compensation: ev_offset,
                }),
                _ => None,
            };

            // Try to load the actual image file
            if let Some(frame) =
                try_load_image_file(&photo.path, id, exposure, focus_dist, photo.timestamp_ms)
            {
                return Some(frame);
            }

            // Fall back to synthetic gradient data
            let width = if photo.width > 0 { photo.width } else { 64 };
            let height = if photo.height > 0 { photo.height } else { 64 };
            let pixel_count = (width * height * 3) as usize;

            let mut data = Vec::with_capacity(pixel_count);
            for y in 0..height {
                for x in 0..width {
                    let r = (x as f32 / width as f32) * (1.0 + ev_offset * 0.1);
                    let g = (y as f32 / height as f32) * (1.0 + ev_offset * 0.1);
                    let b = 0.5 + (i as f32 * 0.1);
                    data.push(r.clamp(0.0, 1.0));
                    data.push(g.clamp(0.0, 1.0));
                    data.push(b.clamp(0.0, 1.0));
                }
            }

            Some(StackFrame {
                id: id.clone(),
                data,
                width,
                height,
                exposure,
                focus_distance: focus_dist,
                timestamp_ms: photo.timestamp_ms,
            })
        })
        .collect()
}

/// Attempt to load and decode an image file into a StackFrame.
///
/// Returns None if the file doesn't exist or can't be decoded.
/// Images are downscaled to max 512px wide for processing speed.
fn try_load_image_file(
    path: &str,
    id: &str,
    exposure: Option<mobile_core::pipeline::stack::FrameExposure>,
    focus_distance: Option<f32>,
    timestamp_ms: u64,
) -> Option<mobile_core::pipeline::stack::StackFrame> {
    use mobile_core::pipeline::stack::StackFrame;
    use mobile_core::raster::RasterImage;
    use std::path::Path;

    let image = RasterImage::from_path(Path::new(path), 512).ok()?;
    Some(StackFrame {
        id: id.to_string(),
        data: image.data,
        width: image.width,
        height: image.height,
        exposure,
        focus_distance,
        timestamp_ms,
    })
}
