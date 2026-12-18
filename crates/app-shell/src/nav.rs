//! Navigation stack management.
//!
//! Implements a stack-based navigator with push, pop, and modal presentation.
//! Platform-agnostic: the UI layer translates platform gestures (Android back
//! button, iOS swipe-back) into [`NavAction`]s.

use crate::route::{Route, RouteArgs};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How a screen is presented.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresentationStyle {
    /// Root screen of a tab — replaces the tab's content.
    TabRoot,
    /// Pushed onto the navigation stack — back button/swipe returns.
    Push,
    /// Presented modally — dismissed by swipe-down or tap-outside.
    Modal,
    /// Full-screen overlay — no system chrome.
    FullScreen,
}

/// A single entry in the navigation stack.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NavEntry {
    pub route: Route,
    pub args: RouteArgs,
    pub presentation: PresentationStyle,
}

impl NavEntry {
    pub fn new(route: Route, args: RouteArgs) -> Self {
        let presentation = route.default_presentation();
        Self {
            route,
            args,
            presentation,
        }
    }

    pub fn with_presentation(mut self, presentation: PresentationStyle) -> Self {
        self.presentation = presentation;
        self
    }
}

/// Actions that can be dispatched to the navigation stack.
#[derive(Clone, Debug)]
pub enum NavAction {
    /// Push a new screen onto the stack.
    Push(Route, RouteArgs),
    /// Pop the top screen from the stack.
    Pop,
    /// Pop to the root of the current tab.
    PopToRoot,
    /// Present a modal screen.
    PresentModal(Route, RouteArgs),
    /// Dismiss the current modal.
    DismissModal,
    /// Switch to a different tab.
    SwitchTab(crate::tab::Tab),
    /// Replace the current screen (no back entry).
    Replace(Route, RouteArgs),
    /// Handle a deep link URL.
    DeepLink(String),
}

/// The navigation stack manager.
///
/// Maintains a per-tab navigation stack plus a modal stack.
/// State is preserved per-tab so switching tabs doesn't lose navigation history.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NavStack {
    /// Per-tab navigation stacks. Each tab has its own stack.
    tab_stacks: HashMap<crate::tab::Tab, Vec<NavEntry>>,
    /// Modal stack (presented on top of everything).
    modal_stack: Vec<NavEntry>,
    /// Currently active tab.
    active_tab: crate::tab::Tab,
    /// Whether onboarding has been completed.
    onboarding_complete: bool,
}

impl NavStack {
    /// Create a new navigation stack with Library as the initial tab.
    pub fn new() -> Self {
        let mut tab_stacks = HashMap::new();
        tab_stacks.insert(
            crate::tab::Tab::Library,
            vec![NavEntry::new(Route::Library, RouteArgs::default())],
        );
        tab_stacks.insert(
            crate::tab::Tab::Capture,
            vec![NavEntry::new(Route::Capture, RouteArgs::default())],
        );
        tab_stacks.insert(
            crate::tab::Tab::Merge,
            vec![NavEntry::new(Route::Merge, RouteArgs::default())],
        );
        tab_stacks.insert(
            crate::tab::Tab::Settings,
            vec![NavEntry::new(Route::Settings, RouteArgs::default())],
        );

        Self {
            tab_stacks,
            modal_stack: Vec::new(),
            active_tab: crate::tab::Tab::Library,
            onboarding_complete: false,
        }
    }

    /// Create a nav stack with onboarding marked as complete.
    pub fn with_onboarding_complete() -> Self {
        let mut stack = Self::new();
        stack.onboarding_complete = true;
        stack
    }

    /// Get the currently visible screen (top of modal stack, or top of active tab stack).
    pub fn current(&self) -> Option<&NavEntry> {
        self.modal_stack.last().or_else(|| {
            self.tab_stacks
                .get(&self.active_tab)
                .and_then(|stack| stack.last())
        })
    }

    /// Get the current route.
    pub fn current_route(&self) -> Option<&Route> {
        self.current().map(|e| &e.route)
    }

    /// Get the active tab.
    pub fn active_tab(&self) -> crate::tab::Tab {
        self.active_tab
    }

    /// Get the navigation stack for the active tab.
    pub fn active_stack(&self) -> &[NavEntry] {
        self.tab_stacks
            .get(&self.active_tab)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Get the modal stack.
    pub fn modal_stack(&self) -> &[NavEntry] {
        &self.modal_stack
    }

    /// Check if a modal is currently presented.
    pub fn has_modal(&self) -> bool {
        !self.modal_stack.is_empty()
    }

    /// Check if the current tab stack can go back (has more than one entry).
    pub fn can_go_back(&self) -> bool {
        if self.has_modal() {
            return true;
        }
        self.tab_stacks
            .get(&self.active_tab)
            .map(|s| s.len() > 1)
            .unwrap_or(false)
    }

    /// Check if onboarding is complete.
    pub fn is_onboarding_complete(&self) -> bool {
        self.onboarding_complete
    }

    /// Mark onboarding as complete.
    pub fn complete_onboarding(&mut self) {
        self.onboarding_complete = true;
    }

    /// Dispatch a navigation action and return the result.
    pub fn dispatch(&mut self, action: NavAction) -> NavResult {
        match action {
            NavAction::Push(route, args) => self.push(route, args),
            NavAction::Pop => self.pop(),
            NavAction::PopToRoot => self.pop_to_root(),
            NavAction::PresentModal(route, args) => self.present_modal(route, args),
            NavAction::DismissModal => self.dismiss_modal(),
            NavAction::SwitchTab(tab) => self.switch_tab(tab),
            NavAction::Replace(route, args) => self.replace(route, args),
            NavAction::DeepLink(url) => self.handle_deep_link(&url),
        }
    }

    fn push(&mut self, route: Route, args: RouteArgs) -> NavResult {
        if route.is_tab() {
            // Tab routes switch tabs instead of pushing
            let tab = crate::tab::Tab::from_route(&route);
            if let Some(tab) = tab {
                return self.switch_tab(tab);
            }
        }

        let entry = NavEntry::new(route, args);
        if let Some(stack) = self.tab_stacks.get_mut(&self.active_tab) {
            stack.push(entry);
        }
        NavResult::Navigated
    }

    fn pop(&mut self) -> NavResult {
        // First try to dismiss modal
        if let Some(_) = self.modal_stack.pop() {
            return NavResult::ModalDismissed;
        }

        // Then pop from active tab stack
        if let Some(stack) = self.tab_stacks.get_mut(&self.active_tab) {
            if stack.len() > 1 {
                stack.pop();
                return NavResult::Navigated;
            }
        }
        NavResult::AtRoot
    }

    fn pop_to_root(&mut self) -> NavResult {
        self.modal_stack.clear();
        if let Some(stack) = self.tab_stacks.get_mut(&self.active_tab) {
            stack.truncate(1);
        }
        NavResult::Navigated
    }

    fn present_modal(&mut self, route: Route, args: RouteArgs) -> NavResult {
        let entry = NavEntry::new(route, args).with_presentation(PresentationStyle::Modal);
        self.modal_stack.push(entry);
        NavResult::ModalPresented
    }

    fn dismiss_modal(&mut self) -> NavResult {
        if self.modal_stack.pop().is_some() {
            NavResult::ModalDismissed
        } else {
            NavResult::NoModal
        }
    }

    fn switch_tab(&mut self, tab: crate::tab::Tab) -> NavResult {
        if self.active_tab == tab {
            // Tapping the same tab pops to root
            return self.pop_to_root();
        }
        self.active_tab = tab;
        // Dismiss any modals when switching tabs
        self.modal_stack.clear();
        NavResult::TabSwitched
    }

    fn replace(&mut self, route: Route, args: RouteArgs) -> NavResult {
        let entry = NavEntry::new(route, args);
        if let Some(stack) = self.tab_stacks.get_mut(&self.active_tab) {
            if let Some(last) = stack.last_mut() {
                *last = entry;
            } else {
                stack.push(entry);
            }
        }
        NavResult::Navigated
    }

    fn handle_deep_link(&mut self, url: &str) -> NavResult {
        let path = url
            .trim_start_matches("pictrix://")
            .trim_start_matches('/');

        let route = match Route::from_path(path) {
            Some(r) => r,
            None => return NavResult::InvalidDeepLink,
        };

        // Parse args from path segments
        let args = self.parse_deep_link_args(path);

        if route.is_tab() {
            if let Some(tab) = crate::tab::Tab::from_route(&route) {
                self.switch_tab(tab);
            }
            NavResult::Navigated
        } else if route.is_modal() {
            self.present_modal(route, args)
        } else {
            self.push(route, args)
        }
    }

    fn parse_deep_link_args(&self, path: &str) -> RouteArgs {
        let mut args = RouteArgs::default();
        let segments: Vec<&str> = path.split('/').collect();

        // /develop/:photoId
        if segments.len() >= 2 {
            match segments[0] {
                "develop" | "export" | "fullscreen" => {
                    args.photo_id = Some(segments[1].to_string());
                }
                "merge" if segments.len() >= 3 && segments[1] == "progress" => {
                    args.job_id = Some(segments[2].to_string());
                }
                _ => {}
            }
        }

        args
    }

    /// Get the back stack depth for the active tab.
    pub fn back_stack_depth(&self) -> usize {
        self.tab_stacks
            .get(&self.active_tab)
            .map(|s| s.len().saturating_sub(1))
            .unwrap_or(0)
    }

    /// Serialize the navigation state for persistence.
    pub fn save_state(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Restore navigation state from a saved string.
    pub fn restore_state(json: &str) -> Option<Self> {
        serde_json::from_str(json).ok()
    }
}

impl Default for NavStack {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of a navigation action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavResult {
    /// Navigation occurred (push/pop/replace).
    Navigated,
    /// A modal was presented.
    ModalPresented,
    /// A modal was dismissed.
    ModalDismissed,
    /// Switched to a different tab.
    TabSwitched,
    /// Already at the root — cannot go back further.
    AtRoot,
    /// No modal to dismiss.
    NoModal,
    /// Deep link URL was invalid.
    InvalidDeepLink,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab::Tab;

    #[test]
    fn test_new_nav_stack() {
        let nav = NavStack::new();
        assert_eq!(nav.active_tab(), Tab::Library);
        assert_eq!(nav.current_route(), Some(&Route::Library));
        assert!(!nav.can_go_back());
        assert!(!nav.has_modal());
    }

    #[test]
    fn test_push_and_pop() {
        let mut nav = NavStack::new();

        let result = nav.dispatch(NavAction::Push(
            Route::Develop,
            RouteArgs::new().with_photo_id("photo-1"),
        ));
        assert_eq!(result, NavResult::Navigated);
        assert_eq!(nav.current_route(), Some(&Route::Develop));
        assert!(nav.can_go_back());

        let result = nav.dispatch(NavAction::Pop);
        assert_eq!(result, NavResult::Navigated);
        assert_eq!(nav.current_route(), Some(&Route::Library));
        assert!(!nav.can_go_back());
    }

    #[test]
    fn test_pop_at_root() {
        let mut nav = NavStack::new();
        let result = nav.dispatch(NavAction::Pop);
        assert_eq!(result, NavResult::AtRoot);
    }

    #[test]
    fn test_modal_presentation() {
        let mut nav = NavStack::new();

        let result = nav.dispatch(NavAction::PresentModal(
            Route::Export,
            RouteArgs::new().with_photo_id("photo-1"),
        ));
        assert_eq!(result, NavResult::ModalPresented);
        assert!(nav.has_modal());
        assert_eq!(nav.current_route(), Some(&Route::Export));

        let result = nav.dispatch(NavAction::DismissModal);
        assert_eq!(result, NavResult::ModalDismissed);
        assert!(!nav.has_modal());
        assert_eq!(nav.current_route(), Some(&Route::Library));
    }

    #[test]
    fn test_tab_switching() {
        let mut nav = NavStack::new();

        let result = nav.dispatch(NavAction::SwitchTab(Tab::Capture));
        assert_eq!(result, NavResult::TabSwitched);
        assert_eq!(nav.active_tab(), Tab::Capture);
        assert_eq!(nav.current_route(), Some(&Route::Capture));

        // Push onto capture stack
        nav.dispatch(NavAction::Push(Route::Develop, RouteArgs::default()));
        assert!(nav.can_go_back());

        // Switch to merge — capture stack is preserved
        nav.dispatch(NavAction::SwitchTab(Tab::Merge));
        assert_eq!(nav.current_route(), Some(&Route::Merge));

        // Switch back to capture — stack is restored
        nav.dispatch(NavAction::SwitchTab(Tab::Capture));
        assert_eq!(nav.current_route(), Some(&Route::Develop));
        assert!(nav.can_go_back());
    }

    #[test]
    fn test_same_tab_pop_to_root() {
        let mut nav = NavStack::new();
        nav.dispatch(NavAction::Push(Route::Develop, RouteArgs::default()));
        nav.dispatch(NavAction::Push(Route::FullScreen, RouteArgs::default()));
        assert_eq!(nav.back_stack_depth(), 2);

        // Tapping the same tab pops to root
        let result = nav.dispatch(NavAction::SwitchTab(Tab::Library));
        assert_eq!(result, NavResult::Navigated);
        assert_eq!(nav.back_stack_depth(), 0);
    }

    #[test]
    fn test_deep_link() {
        let mut nav = NavStack::new();

        let result = nav.dispatch(NavAction::DeepLink(
            "pictrix://develop/photo-123".to_string(),
        ));
        assert_eq!(result, NavResult::Navigated);
        assert_eq!(nav.current_route(), Some(&Route::Develop));

        let current = nav.current().unwrap();
        assert_eq!(current.args.photo_id, Some("photo-123".to_string()));
    }

    #[test]
    fn test_deep_link_tab() {
        let mut nav = NavStack::new();
        let result = nav.dispatch(NavAction::DeepLink("pictrix://capture".to_string()));
        assert_eq!(result, NavResult::Navigated);
        assert_eq!(nav.active_tab(), Tab::Capture);
    }

    #[test]
    fn test_deep_link_invalid() {
        let mut nav = NavStack::new();
        let result = nav.dispatch(NavAction::DeepLink("pictrix://unknown".to_string()));
        assert_eq!(result, NavResult::InvalidDeepLink);
    }

    #[test]
    fn test_modal_dismissed_on_tab_switch() {
        let mut nav = NavStack::new();
        nav.dispatch(NavAction::PresentModal(Route::Export, RouteArgs::default()));
        assert!(nav.has_modal());

        nav.dispatch(NavAction::SwitchTab(Tab::Settings));
        assert!(!nav.has_modal());
    }

    #[test]
    fn test_state_persistence() {
        let mut nav = NavStack::new();
        nav.dispatch(NavAction::Push(
            Route::Develop,
            RouteArgs::new().with_photo_id("photo-42"),
        ));
        nav.dispatch(NavAction::SwitchTab(Tab::Capture));

        let saved = nav.save_state();
        let restored = NavStack::restore_state(&saved).unwrap();

        assert_eq!(restored.active_tab(), Tab::Capture);
    }

    #[test]
    fn test_onboarding() {
        let mut nav = NavStack::new();
        assert!(!nav.is_onboarding_complete());
        nav.complete_onboarding();
        assert!(nav.is_onboarding_complete());
    }

    #[test]
    fn test_replace() {
        let mut nav = NavStack::new();
        nav.dispatch(NavAction::Push(Route::Develop, RouteArgs::default()));
        assert_eq!(nav.back_stack_depth(), 1);

        nav.dispatch(NavAction::Replace(
            Route::MergeProgress,
            RouteArgs::new().with_job_id("job-1"),
        ));
        assert_eq!(nav.current_route(), Some(&Route::MergeProgress));
        assert_eq!(nav.back_stack_depth(), 1); // Replace doesn't add depth
    }
}
