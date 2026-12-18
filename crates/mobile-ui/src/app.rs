//! Main application wrapper — connects navigation, state, and screens.

use app_shell::{NavAction, NavStack, Route};
use design_tokens::TokenProvider;
use mobile_app::state::AppState;
use mobile_app::Platform;
use std::sync::Arc;

/// The main mobile application.
///
/// Owns the navigation stack, app state, platform services, and token provider.
/// Renders the current screen based on navigation state.
pub struct MobileApp {
    /// Navigation stack from app-shell.
    pub nav: NavStack,
    /// Application state from mobile-app.
    pub state: AppState,
    /// Platform service provider.
    pub platform: Arc<dyn Platform>,
    /// Design token provider.
    pub tokens: Arc<dyn TokenProvider>,
}

impl MobileApp {
    pub fn new(platform: Arc<dyn Platform>, tokens: Arc<dyn TokenProvider>) -> Self {
        Self {
            nav: NavStack::new(),
            state: AppState::new(),
            platform,
            tokens,
        }
    }

    /// Dispatch a navigation action.
    pub fn navigate(&mut self, action: NavAction) {
        self.nav.dispatch(action);
    }

    /// Render the app into an egui context.
    pub fn render(&mut self, ctx: &egui::Context) {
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
            Some(Route::MergeProgress) => {
                crate::screens::merge_progress::render(self, ctx)
            }
            _ => crate::screens::library::render(self, ctx),
        }

        // Render tab bar if on a tab root
        if self.nav.current_route().map(|r| r.is_tab()).unwrap_or(false) {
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
                Route::MergeFramePicker => {
                    crate::screens::frame_picker::render(self, ctx)
                }
                Route::FullScreen => crate::screens::fullscreen::render(self, ctx),
                _ => {}
            }
        }
    }
}
