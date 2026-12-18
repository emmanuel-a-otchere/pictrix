//! Screen route definitions.
//!
//! Routes identify screens in the navigation hierarchy. Each route maps to
//! a screen constructor in the `mobile-ui` crate. Routes can carry arguments
//! (e.g., photo ID for Develop screen).

use serde::{Deserialize, Serialize};

/// A screen route identifier.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Route {
    /// S0: Onboarding (first launch)
    Onboarding,
    /// S1: Library tab — photo grid and import
    Library,
    /// S2: Capture tab — camera and capture modes
    Capture,
    /// S3: Merge tab — stacking job hub
    Merge,
    /// S8: Settings tab
    Settings,
    /// S4: Develop — photo editing (pushed)
    Develop,
    /// S5: Export dialog (modal)
    Export,
    /// S6: Merge frame picker (modal)
    MergeFramePicker,
    /// S7: Merge progress (pushed or modal)
    MergeProgress,
    /// S9: Full screen photo view (modal)
    FullScreen,
}

impl Route {
    /// Returns true if this route is a main tab (part of the tab bar).
    pub fn is_tab(&self) -> bool {
        matches!(
            self,
            Route::Library | Route::Capture | Route::Merge | Route::Settings
        )
    }

    /// Returns true if this route is presented as a modal.
    pub fn is_modal(&self) -> bool {
        matches!(
            self,
            Route::Export | Route::MergeFramePicker | Route::FullScreen
        )
    }

    /// Returns true if this route is presented as a push onto the stack.
    pub fn is_push(&self) -> bool {
        matches!(self, Route::Develop | Route::MergeProgress)
    }

    /// Get the default presentation style for this route.
    pub fn default_presentation(&self) -> crate::nav::PresentationStyle {
        if self.is_modal() {
            crate::nav::PresentationStyle::Modal
        } else if self.is_push() {
            crate::nav::PresentationStyle::Push
        } else {
            crate::nav::PresentationStyle::TabRoot
        }
    }

    /// Get the route path string (for deep linking).
    pub fn path(&self) -> &'static str {
        match self {
            Route::Onboarding => "/onboarding",
            Route::Library => "/library",
            Route::Capture => "/capture",
            Route::Merge => "/merge",
            Route::Settings => "/settings",
            Route::Develop => "/develop",
            Route::Export => "/export",
            Route::MergeFramePicker => "/merge/pick",
            Route::MergeProgress => "/merge/progress",
            Route::FullScreen => "/fullscreen",
        }
    }

    /// Parse a route from a path string (for deep linking).
    pub fn from_path(path: &str) -> Option<Self> {
        let path = path.trim_start_matches('/');
        let segment = path.split('/').next()?;
        match segment {
            "onboarding" => Some(Route::Onboarding),
            "library" => Some(Route::Library),
            "capture" => Some(Route::Capture),
            "merge" => {
                if path.starts_with("merge/pick") {
                    Some(Route::MergeFramePicker)
                } else if path.starts_with("merge/progress") {
                    Some(Route::MergeProgress)
                } else {
                    Some(Route::Merge)
                }
            }
            "settings" => Some(Route::Settings),
            "develop" => Some(Route::Develop),
            "export" => Some(Route::Export),
            "fullscreen" => Some(Route::FullScreen),
            _ => None,
        }
    }
}

/// Arguments passed to a route when navigating.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RouteArgs {
    /// Photo ID for Develop, Export, FullScreen routes.
    pub photo_id: Option<String>,
    /// Job ID for MergeProgress route.
    pub job_id: Option<String>,
    /// Selected frame IDs for MergeFramePicker route.
    pub frame_ids: Vec<String>,
    /// Stack type hint for MergeFramePicker route.
    pub stack_type: Option<String>,
    /// Source route for back navigation context.
    pub source: Option<String>,
}

impl RouteArgs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_photo_id(mut self, id: impl Into<String>) -> Self {
        self.photo_id = Some(id.into());
        self
    }

    pub fn with_job_id(mut self, id: impl Into<String>) -> Self {
        self.job_id = Some(id.into());
        self
    }

    pub fn with_frame_ids(mut self, ids: Vec<String>) -> Self {
        self.frame_ids = ids;
        self
    }

    pub fn with_stack_type(mut self, stack_type: impl Into<String>) -> Self {
        self.stack_type = Some(stack_type.into());
        self
    }

    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_route_is_tab() {
        assert!(Route::Library.is_tab());
        assert!(Route::Capture.is_tab());
        assert!(Route::Merge.is_tab());
        assert!(Route::Settings.is_tab());
        assert!(!Route::Develop.is_tab());
        assert!(!Route::Export.is_tab());
    }

    #[test]
    fn test_route_is_modal() {
        assert!(Route::Export.is_modal());
        assert!(Route::MergeFramePicker.is_modal());
        assert!(Route::FullScreen.is_modal());
        assert!(!Route::Develop.is_modal());
        assert!(!Route::Library.is_modal());
    }

    #[test]
    fn test_route_is_push() {
        assert!(Route::Develop.is_push());
        assert!(Route::MergeProgress.is_push());
        assert!(!Route::Export.is_push());
        assert!(!Route::Library.is_push());
    }

    #[test]
    fn test_route_paths() {
        assert_eq!(Route::Library.path(), "/library");
        assert_eq!(Route::Develop.path(), "/develop");
        assert_eq!(Route::MergeFramePicker.path(), "/merge/pick");
    }

    #[test]
    fn test_route_from_path() {
        assert_eq!(Route::from_path("/library"), Some(Route::Library));
        assert_eq!(Route::from_path("/develop/123"), Some(Route::Develop));
        assert_eq!(
            Route::from_path("/merge/pick"),
            Some(Route::MergeFramePicker)
        );
        assert_eq!(
            Route::from_path("/merge/progress/abc"),
            Some(Route::MergeProgress)
        );
        assert_eq!(Route::from_path("/unknown"), None);
    }

    #[test]
    fn test_route_args_builder() {
        let args = RouteArgs::new()
            .with_photo_id("photo-123")
            .with_source("/library");

        assert_eq!(args.photo_id, Some("photo-123".to_string()));
        assert_eq!(args.source, Some("/library".to_string()));
    }

    #[test]
    fn test_default_presentation() {
        assert_eq!(
            Route::Library.default_presentation(),
            crate::nav::PresentationStyle::TabRoot
        );
        assert_eq!(
            Route::Develop.default_presentation(),
            crate::nav::PresentationStyle::Push
        );
        assert_eq!(
            Route::Export.default_presentation(),
            crate::nav::PresentationStyle::Modal
        );
    }
}
