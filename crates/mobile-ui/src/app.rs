//! Main application wrapper — connects navigation, state, and screens.

use app_shell::{NavAction, NavStack, Route};
use design_tokens::TokenProvider;
use mobile_app::services::MergeService;
use mobile_app::state::{AppState, LibraryPhoto, MergeJobStatus};
use mobile_app::Platform;
use mobile_core::pipeline::stack::{StackFrame, StackOptions};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Message from background job threads to the UI.
pub enum UiJobMessage {
    Progress {
        job_id: String,
        progress: f32,
        phase: String,
    },
    Complete {
        job_id: String,
        success: bool,
        result_photo: Option<LibraryPhoto>,
        error: Option<String>,
    },
}

/// The main mobile application.
///
/// Owns the navigation stack, app state, platform services, and token provider.
/// Renders the current screen based on navigation state.
///
/// Background jobs (merge, export) communicate back via channels polled
/// each frame in `render()`.
pub struct MobileApp {
    /// Navigation stack from app-shell.
    pub nav: NavStack,
    /// Application state from mobile-app.
    pub state: AppState,
    /// Platform service provider.
    pub platform: Arc<dyn Platform>,
    /// Design token provider.
    pub tokens: Arc<dyn TokenProvider>,
    /// Merge service for stacking operations.
    merge_service: Arc<MergeService>,
    /// Channel for receiving background job updates.
    job_rx: Receiver<UiJobMessage>,
    /// Channel sender cloned for spawning jobs.
    job_tx: Sender<UiJobMessage>,
    /// Cancellation flags for running jobs.
    cancel_flags: std::collections::HashMap<String, Arc<AtomicBool>>,
    preview_cache: crate::preview::PreviewCache,
}

impl MobileApp {
    pub fn new(platform: Arc<dyn Platform>, tokens: Arc<dyn TokenProvider>) -> Self {
        let (job_tx, job_rx) = channel();
        let merge_service = Arc::new(MergeService::new(platform.clone()));
        Self {
            nav: NavStack::new(),
            state: AppState::new(),
            platform,
            tokens,
            merge_service,
            job_rx,
            job_tx,
            cancel_flags: std::collections::HashMap::new(),
            preview_cache: crate::preview::PreviewCache::default(),
        }
    }

    /// Dispatch a navigation action.
    pub fn navigate(&mut self, action: NavAction) {
        self.nav.dispatch(action);
    }

    pub fn develop_preview(
        &mut self,
        ctx: &egui::Context,
    ) -> Option<Result<crate::preview::RenderedPreview, String>> {
        let photo_id = self.state.develop.photo_id.clone()?;
        let photo = self.state.library.get_photo(&photo_id)?.clone();
        let revision = self.state.develop.revision;
        let exposure = self.state.develop.exposure;
        let geometry = self.state.develop.geometry;
        Some(
            self.preview_cache
                .get(ctx, &photo, revision, exposure, geometry),
        )
    }

    /// Start executing a merge job in the background.
    ///
    /// Call this after creating a merge job with `start_merge`.
    /// Frame data must be provided as `StackFrame`s.
    pub fn execute_merge_job(&mut self, job_id: &str, frames: Vec<StackFrame>) {
        let kind = match self.state.merge.jobs.iter().find(|j| j.id == job_id) {
            Some(j) => j.kind,
            None => return,
        };

        let options = match self.merge_service.default_options(kind) {
            Ok(options) => options,
            Err(error) => {
                self.state.merge.last_error = Some(error.to_string());
                self.state
                    .merge
                    .update_job(job_id, MergeJobStatus::Failed, 0.0, "Failed");
                return;
            }
        };

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.cancel_flags
            .insert(job_id.to_string(), cancel_flag.clone());

        let tx = self.job_tx.clone();
        let merge_service = self.merge_service.clone();

        // Take a snapshot of the merge state needed by the background thread
        let job_snapshot = {
            let job = self
                .state
                .merge
                .jobs
                .iter()
                .find(|j| j.id == job_id)
                .unwrap();
            (job.id.clone(), job.kind, job.frame_ids.clone())
        };

        std::thread::spawn(move || {
            run_merge_background(
                merge_service,
                job_snapshot.0,
                kind,
                frames,
                options,
                tx,
                cancel_flag,
            );
        });

        // Update job status to Running
        self.state
            .merge
            .update_job(job_id, MergeJobStatus::Running, 0.0, "Starting");
    }

    /// Cancel a running merge job.
    pub fn cancel_merge_job(&mut self, job_id: &str) {
        if let Some(flag) = self.cancel_flags.get(job_id) {
            flag.store(true, Ordering::Relaxed);
        }
        self.state
            .merge
            .update_job(job_id, MergeJobStatus::Cancelled, 0.0, "Cancelled");
    }

    /// Poll background job messages and update state.
    /// Called each frame from `render()`.
    fn poll_job_messages(&mut self) {
        while let Ok(msg) = self.job_rx.try_recv() {
            match msg {
                UiJobMessage::Progress {
                    job_id,
                    progress,
                    phase,
                } => {
                    self.state
                        .merge
                        .update_job(&job_id, MergeJobStatus::Running, progress, &phase);
                }
                UiJobMessage::Complete {
                    job_id,
                    success,
                    result_photo,
                    error,
                } => {
                    self.cancel_flags.remove(&job_id);
                    if success {
                        if let Some(photo) = result_photo {
                            let photo_id = photo.id.clone();
                            if self.state.library.get_photo(&photo_id).is_none() {
                                self.state.library.add_photo(photo);
                            }
                            self.state.merge.update_job(
                                &job_id,
                                MergeJobStatus::Complete,
                                1.0,
                                "Complete",
                            );
                            if let Some(job) =
                                self.state.merge.jobs.iter_mut().find(|j| j.id == job_id)
                            {
                                job.result_photo_id = Some(photo_id);
                            }
                        } else {
                            self.state.merge.update_job(
                                &job_id,
                                MergeJobStatus::Failed,
                                0.0,
                                "Failed",
                            );
                        }
                    } else {
                        self.state
                            .merge
                            .update_job(&job_id, MergeJobStatus::Failed, 0.0, "Failed");
                        if let Some(job) = self.state.merge.jobs.iter_mut().find(|j| j.id == job_id)
                        {
                            job.error_message = error;
                        }
                    }
                }
            }
        }
    }

    /// Render the app into an egui context.
    pub fn render(&mut self, ctx: &egui::Context) {
        // Poll background job messages first
        self.poll_job_messages();

        // Request repaint if any jobs are running (for progress updates)
        if self.state.merge.active_count() > 0 {
            ctx.request_repaint();
        }

        // Apply theme to egui context
        {
            let cc = design_components::ComponentContext::new(self.tokens.as_ref());
            cc.apply_to_egui(ctx);
        }

        // Render based on current route
        if !self.nav.is_onboarding_complete() {
            crate::screens::onboarding::render(self, ctx);
            return;
        }

        // Check for modal first
        if self.nav.has_modal() {
            self.render_current_tab(ctx);
            self.render_modal(ctx);
            return;
        }

        // Render the current screen
        match self.nav.current_route() {
            Some(Route::Library) => crate::screens::library::render(self, ctx),
            Some(Route::Capture) => crate::screens::capture::render(self, ctx),
            Some(Route::Merge) => crate::screens::merge::render(self, ctx),
            Some(Route::Settings) => crate::screens::settings::render(self, ctx),
            Some(Route::Develop) => crate::screens::develop::render(self, ctx),
            Some(Route::MergeProgress) => crate::screens::merge_progress::render(self, ctx),
            _ => crate::screens::library::render(self, ctx),
        }

        // Render tab bar if on a tab root
        if self
            .nav
            .current_route()
            .map(|r| r.is_tab())
            .unwrap_or(false)
        {
            crate::screens::tab_bar::render(self, ctx);
        }
    }

    fn render_current_tab(&mut self, ctx: &egui::Context) {
        match self.nav.active_tab() {
            app_shell::Tab::Library => crate::screens::library::render(self, ctx),
            app_shell::Tab::Capture => crate::screens::capture::render(self, ctx),
            app_shell::Tab::Merge => crate::screens::merge::render(self, ctx),
            app_shell::Tab::Settings => crate::screens::settings::render(self, ctx),
        }
    }

    fn render_modal(&mut self, ctx: &egui::Context) {
        if let Some(entry) = self.nav.modal_stack().last() {
            match entry.route {
                Route::Export => crate::screens::export::render(self, ctx),
                Route::MergeFramePicker => crate::screens::frame_picker::render(self, ctx),
                Route::FullScreen => crate::screens::fullscreen::render(self, ctx),
                _ => {}
            }
        }
    }
}

/// Run a merge job on a background thread.
fn run_merge_background(
    merge_service: Arc<MergeService>,
    job_id: String,
    kind: mobile_core::pipeline::stack::StackKind,
    frames: Vec<StackFrame>,
    options: StackOptions,
    tx: Sender<UiJobMessage>,
    cancel: Arc<AtomicBool>,
) {
    let _ = tx.send(UiJobMessage::Progress {
        job_id: job_id.clone(),
        progress: 0.0,
        phase: "Starting".to_string(),
    });

    if cancel.load(Ordering::Relaxed) {
        let _ = tx.send(UiJobMessage::Complete {
            job_id: job_id.clone(),
            success: false,
            result_photo: None,
            error: Some("Cancelled".to_string()),
        });
        return;
    }

    // Create a temporary MergeState for the background thread
    let mut temp_state = mobile_app::state::MergeState::new();
    temp_state.add_job(mobile_app::state::MergeJob {
        id: job_id.clone(),
        kind,
        status: MergeJobStatus::Running,
        progress: 0.0,
        phase: "Starting".to_string(),
        frame_ids: vec![],
        result_photo_id: None,
        error_message: None,
        created_at_ms: 0,
    });

    let tx_clone = tx.clone();
    let job_id_clone = job_id.clone();

    let result = merge_service.execute_merge(
        &mut temp_state,
        &job_id,
        frames,
        options,
        &mut |progress, phase| {
            let _ = tx_clone.send(UiJobMessage::Progress {
                job_id: job_id_clone.clone(),
                progress,
                phase: phase.to_string(),
            });
        },
    );

    match result {
        Ok(output) => match merge_service.save_output(&output, &job_id) {
            Ok(photo) => {
                let _ = tx.send(UiJobMessage::Complete {
                    job_id: job_id.clone(),
                    success: true,
                    result_photo: Some(photo),
                    error: None,
                });
            }
            Err(error) => {
                let _ = tx.send(UiJobMessage::Complete {
                    job_id: job_id.clone(),
                    success: false,
                    result_photo: None,
                    error: Some(error.to_string()),
                });
            }
        },
        Err(e) => {
            let _ = tx.send(UiJobMessage::Complete {
                job_id: job_id.clone(),
                success: false,
                result_photo: None,
                error: Some(e.to_string()),
            });
        }
    }
}
