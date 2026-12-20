//! S3: Merge tab — stacking job hub.

use crate::app::MobileApp;
use app_shell::{NavAction, Route, RouteArgs};
use design_components::button::{ButtonVariant, ThemedButton};
use design_components::card::ThemedCard;
use design_components::stacking::stack_progress::StackProgressRing;
use design_components::ComponentContext;
use design_tokens::semantic;
use mobile_app::state::{LibraryPhoto, MergeJob, MergeJobStatus};
use mobile_core::pipeline::image_loader::{load_image, LoadedImage};
use mobile_core::pipeline::raw_loader::CaptureMetadata;
use mobile_core::pipeline::stack::{FrameExposure, StackKind};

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
    use std::path::Path;

    let mut frames = Vec::with_capacity(frame_ids.len());
    for id in frame_ids {
        let photo = state
            .library
            .get_photo(id)
            .ok_or_else(|| format!("Photo {id} is no longer in the library"))?;
        let loaded = load_image(Path::new(&photo.path), 512)
            .map_err(|error| format!("Could not decode {}: {error}", photo.name))?;
        frames.push(stack_frame_from_image(photo, id, kind, loaded)?);
    }
    Ok(frames)
}

fn stack_frame_from_image(
    photo: &LibraryPhoto,
    id: &str,
    kind: StackKind,
    loaded: LoadedImage,
) -> Result<mobile_core::pipeline::stack::StackFrame, String> {
    let image = loaded.raster;
    let raw_metadata = loaded.capture_metadata;
    let metadata = photo.capture_metadata.as_ref();
    let exposure = match kind {
        StackKind::Hdr => Some(
            exposure_from_capture(raw_metadata.as_ref())
                .or_else(|| exposure_from_metadata(metadata))
                .ok_or_else(|| format!("{} is missing valid exposure metadata", photo.name))?,
        ),
        StackKind::Night => exposure_from_capture(raw_metadata.as_ref())
            .or_else(|| exposure_from_metadata(metadata)),
        _ => None,
    };
    let focus_distance = match kind {
        StackKind::Focus => raw_metadata
            .as_ref()
            .and_then(|metadata| valid_focus_distance(metadata.focus_distance_m))
            .or_else(|| {
                metadata.and_then(|metadata| valid_focus_distance(metadata.focus_distance_m))
            }),
        _ => None,
    };
    let timestamp_ms = raw_metadata
        .as_ref()
        .map(|metadata| metadata.timestamp_ms)
        .filter(|timestamp| *timestamp > 0)
        .unwrap_or(photo.timestamp_ms);
    Ok(mobile_core::pipeline::stack::StackFrame {
        id: id.to_string(),
        data: image.data,
        width: image.width,
        height: image.height,
        exposure,
        focus_distance,
        timestamp_ms,
        source_kind: image.source_kind,
    })
}

fn exposure_from_capture(metadata: Option<&CaptureMetadata>) -> Option<FrameExposure> {
    let metadata = metadata?;
    build_exposure(
        metadata.shutter_seconds,
        metadata.iso,
        metadata.aperture,
        metadata.ev_compensation,
    )
}

fn exposure_from_metadata(
    metadata: Option<&mobile_app::platform::FrameMetadata>,
) -> Option<FrameExposure> {
    let metadata = metadata?;
    build_exposure(
        metadata.shutter_seconds,
        metadata.iso,
        metadata.aperture,
        metadata.ev_compensation,
    )
}

fn build_exposure(
    shutter_seconds: f32,
    iso: f32,
    aperture: f32,
    ev_compensation: f32,
) -> Option<FrameExposure> {
    if !shutter_seconds.is_finite()
        || !iso.is_finite()
        || !aperture.is_finite()
        || !ev_compensation.is_finite()
        || shutter_seconds <= 0.0
        || iso <= 0.0
        || aperture <= 0.0
    {
        return None;
    }
    Some(FrameExposure {
        shutter_seconds,
        iso,
        aperture,
        ev_compensation,
    })
}

fn valid_focus_distance(distance: f32) -> Option<f32> {
    (distance.is_finite() && distance > 0.0).then_some(distance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mobile_app::platform::FrameMetadata;
    use mobile_app::state::AppState;
    use mobile_core::raster::{RasterImage, RasterSourceKind};
    use std::path::PathBuf;

    fn raw_photo() -> LibraryPhoto {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../mobile-core/tests/fixtures/raw/gain-common.dng");
        LibraryPhoto {
            id: "raw".to_string(),
            name: "gain-common.dng".to_string(),
            path: path.display().to_string(),
            width: 64,
            height: 64,
            format: "dng".to_string(),
            size_bytes: 0,
            timestamp_ms: 123,
            has_edits: false,
            stack_kind: None,
            rating: 0,
            favorite: false,
            color_label: None,
            capture_metadata: Some(FrameMetadata {
                shutter_seconds: 1.0 / 30.0,
                iso: 100.0,
                aperture: 4.0,
                focus_distance_m: 9.0,
                timestamp_ms: 123,
                ..FrameMetadata::default()
            }),
        }
    }

    #[test]
    fn merge_loads_real_raw_pixels_and_uses_library_metadata_fallback() {
        let mut state = AppState::new();
        state.library.add_photo(raw_photo());
        let frames = load_stack_frames(&state, &["raw".to_string()], StackKind::Night).unwrap();
        assert_eq!(frames.len(), 1);
        let frame = &frames[0];
        assert_eq!(frame.source_kind, RasterSourceKind::Raw);
        assert_eq!((frame.width, frame.height), (64, 64));
        assert_eq!(frame.data.len(), 64 * 64 * 3);
        assert_eq!(frame.timestamp_ms, 123);
        let exposure = frame.exposure.unwrap();
        assert_eq!(exposure.shutter_seconds, 1.0 / 30.0);
        assert_eq!(exposure.iso, 100.0);
        assert_eq!(exposure.aperture, 4.0);
    }

    #[test]
    fn decoded_raw_metadata_takes_precedence_for_merge_frames() {
        let loaded = LoadedImage {
            raster: RasterImage::new(1, 1, vec![0.1, 0.2, 0.3])
                .unwrap()
                .with_source_kind(RasterSourceKind::Raw),
            capture_metadata: Some(CaptureMetadata {
                shutter_seconds: 1.0 / 500.0,
                iso: 800.0,
                aperture: 2.8,
                focus_distance_m: 1.25,
                ev_compensation: -0.5,
                timestamp_ms: 999,
                ..CaptureMetadata::default()
            }),
        };
        let photo = raw_photo();
        let night =
            stack_frame_from_image(&photo, "raw", StackKind::Night, loaded.clone()).unwrap();
        let exposure = night.exposure.unwrap();
        assert_eq!(exposure.shutter_seconds, 1.0 / 500.0);
        assert_eq!(exposure.iso, 800.0);
        assert_eq!(exposure.aperture, 2.8);
        assert_eq!(exposure.ev_compensation, -0.5);
        assert_eq!(night.timestamp_ms, 999);

        let focus = stack_frame_from_image(&photo, "raw", StackKind::Focus, loaded).unwrap();
        assert_eq!(focus.focus_distance, Some(1.25));
        assert_eq!(focus.timestamp_ms, 999);
    }
}
