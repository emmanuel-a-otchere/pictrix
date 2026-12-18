//! Per-screen state preservation.
//!
//! Defines the trait and storage for preserving screen state across
//! navigation events. Each screen's state is owned by `mobile-app` but
//! the shell tracks which states need preservation and restoration.

use crate::route::Route;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Marker trait for screen state that can be preserved across navigation.
///
/// Implementations live in `mobile-app` — this crate only defines the
/// preservation contract.
pub trait ScreenState: Send + Sync {
    /// Unique identifier for this state type.
    fn state_key(&self) -> &str;

    /// Serialize state for persistence.
    fn serialize_state(&self) -> String;

    /// Whether this state should be preserved when navigating away.
    fn should_preserve(&self) -> bool {
        true
    }

    /// Called when the screen is about to be navigated away from.
    fn on_navigate_away(&mut self) {}

    /// Called when the screen is navigated back to.
    fn on_navigate_back(&mut self) {}
}

/// Which screens should preserve state on navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreservationPolicy {
    /// State is always preserved (Library scroll, Develop edits).
    Always,
    /// State is preserved only within the same session.
    SessionOnly,
    /// State is never preserved (reset on each visit).
    Never,
    /// State is preserved only if the screen is in the back stack.
    BackStackOnly,
}

impl PreservationPolicy {
    /// Get the default preservation policy for a route.
    pub fn for_route(route: &Route) -> Self {
        match route {
            Route::Library => PreservationPolicy::Always,
            Route::Capture => PreservationPolicy::SessionOnly,
            Route::Merge => PreservationPolicy::Always,
            Route::Settings => PreservationPolicy::Always,
            Route::Develop => PreservationPolicy::BackStackOnly,
            Route::Export => PreservationPolicy::Never,
            Route::MergeFramePicker => PreservationPolicy::SessionOnly,
            Route::MergeProgress => PreservationPolicy::BackStackOnly,
            Route::FullScreen => PreservationPolicy::Never,
            Route::Onboarding => PreservationPolicy::Never,
        }
    }
}

/// Registry of preserved screen states.
///
/// The shell uses this to save/restore state when navigating.
/// Actual state objects live in `mobile-app`; this registry tracks
/// serialization and restoration metadata.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StateRegistry {
    /// Serialized state per screen key.
    states: HashMap<String, String>,
    /// Preservation policy per route.
    policies: HashMap<String, PreservationPolicy>,
}

impl StateRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Save a screen's serialized state.
    pub fn save(&mut self, key: &str, serialized: String) {
        self.states.insert(key.to_string(), serialized);
    }

    /// Load a screen's serialized state.
    pub fn load(&self, key: &str) -> Option<&str> {
        self.states.get(key).map(|s| s.as_str())
    }

    /// Remove a screen's saved state.
    pub fn remove(&mut self, key: &str) {
        self.states.remove(key);
    }

    /// Check if a screen has saved state.
    pub fn has_state(&self, key: &str) -> bool {
        self.states.contains_key(key)
    }

    /// Set the preservation policy for a route.
    pub fn set_policy(&mut self, route: &Route, policy: PreservationPolicy) {
        self.policies
            .insert(format!("{:?}", route), policy);
    }

    /// Get the preservation policy for a route.
    pub fn policy(&self, route: &Route) -> PreservationPolicy {
        self.policies
            .get(&format!("{:?}", route))
            .copied()
            .unwrap_or_else(|| PreservationPolicy::for_route(route))
    }

    /// Clear all saved states (e.g., on logout or reset).
    pub fn clear_all(&mut self) {
        self.states.clear();
    }

    /// Clear states for screens that should not be preserved across sessions.
    pub fn clear_session_only(&mut self) {
        let to_remove: Vec<String> = self
            .policies
            .iter()
            .filter(|(_, p)| **p == PreservationPolicy::SessionOnly)
            .map(|(k, _)| k.clone())
            .collect();
        for key in to_remove {
            self.states.remove(&key);
        }
    }
}

/// State keys for each screen — used by `mobile-app` to store/retrieve state.
pub mod state_keys {
    pub const ONBOARDING: &str = "onboarding";
    pub const LIBRARY: &str = "library";
    pub const CAPTURE: &str = "capture";
    pub const MERGE_LIST: &str = "merge_list";
    pub const SETTINGS: &str = "settings";
    pub const DEVELOP: &str = "develop";
    pub const EXPORT: &str = "export";
    pub const FRAME_PICKER: &str = "frame_picker";
    pub const MERGE_PROGRESS: &str = "merge_progress";
    pub const FULL_SCREEN: &str = "full_screen";

    /// Get the state key for a route.
    pub fn for_route(route: &crate::route::Route) -> &'static str {
        match route {
            crate::route::Route::Onboarding => ONBOARDING,
            crate::route::Route::Library => LIBRARY,
            crate::route::Route::Capture => CAPTURE,
            crate::route::Route::Merge => MERGE_LIST,
            crate::route::Route::Settings => SETTINGS,
            crate::route::Route::Develop => DEVELOP,
            crate::route::Route::Export => EXPORT,
            crate::route::Route::MergeFramePicker => FRAME_PICKER,
            crate::route::Route::MergeProgress => MERGE_PROGRESS,
            crate::route::Route::FullScreen => FULL_SCREEN,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preservation_policy_for_route() {
        assert_eq!(
            PreservationPolicy::for_route(&Route::Library),
            PreservationPolicy::Always
        );
        assert_eq!(
            PreservationPolicy::for_route(&Route::Develop),
            PreservationPolicy::BackStackOnly
        );
        assert_eq!(
            PreservationPolicy::for_route(&Route::Export),
            PreservationPolicy::Never
        );
    }

    #[test]
    fn test_state_registry_save_load() {
        let mut registry = StateRegistry::new();
        registry.save("library", "{\"scroll\":500}".to_string());

        assert!(registry.has_state("library"));
        assert_eq!(registry.load("library"), Some("{\"scroll\":500}"));

        registry.remove("library");
        assert!(!registry.has_state("library"));
    }

    #[test]
    fn test_state_registry_policies() {
        let mut registry = StateRegistry::new();
        registry.set_policy(&Route::Library, PreservationPolicy::Never);

        assert_eq!(
            registry.policy(&Route::Library),
            PreservationPolicy::Never
        );
        // Default policy for unknown routes
        assert_eq!(
            registry.policy(&Route::Capture),
            PreservationPolicy::SessionOnly
        );
    }

    #[test]
    fn test_clear_session_only() {
        let mut registry = StateRegistry::new();
        registry.set_policy(&Route::Capture, PreservationPolicy::SessionOnly);
        registry.set_policy(&Route::Library, PreservationPolicy::Always);
        registry.save("Capture", "data".to_string());
        registry.save("Library", "data".to_string());

        registry.clear_session_only();

        // Session-only states are cleared
        assert!(!registry.has_state("Capture"));
        // Always-preserved states remain
        assert!(registry.has_state("Library"));
    }

    #[test]
    fn test_state_keys_for_route() {
        assert_eq!(state_keys::for_route(&Route::Library), "library");
        assert_eq!(state_keys::for_route(&Route::Develop), "develop");
        assert_eq!(state_keys::for_route(&Route::MergeProgress), "merge_progress");
    }
}
