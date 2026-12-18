//! Main tab bar state.
//!
//! Defines the four main tabs (Library, Capture, Merge, Settings) and
//! their associated state. Each tab preserves its own navigation stack
//! and screen state independently.

use crate::route::Route;
use serde::{Deserialize, Serialize};

/// Main application tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tab {
    /// S1: Photo library — browse, import, multi-select
    Library,
    /// S2: Camera capture — photo, HDR, pano, focus, burst, night
    Capture,
    /// S3: Merge hub — active jobs, history, new merge
    Merge,
    /// S8: Settings — appearance, capture, processing, storage
    Settings,
}

impl Tab {
    /// All tabs in display order.
    pub const ALL: [Tab; 4] = [Tab::Library, Tab::Capture, Tab::Merge, Tab::Settings];

    /// Get the tab's display label.
    pub fn label(&self) -> &'static str {
        match self {
            Tab::Library => "Library",
            Tab::Capture => "Capture",
            Tab::Merge => "Merge",
            Tab::Settings => "Settings",
        }
    }

    /// Get the tab's icon name (resolved by the UI layer).
    pub fn icon_name(&self) -> &'static str {
        match self {
            Tab::Library => "photo_library",
            Tab::Capture => "camera_alt",
            Tab::Merge => "layers",
            Tab::Settings => "settings",
        }
    }

    /// Get the root route for this tab.
    pub fn root_route(&self) -> Route {
        match self {
            Tab::Library => Route::Library,
            Tab::Capture => Route::Capture,
            Tab::Merge => Route::Merge,
            Tab::Settings => Route::Settings,
        }
    }

    /// Get the tab index (0-3) for tab bar positioning.
    pub fn index(&self) -> usize {
        match self {
            Tab::Library => 0,
            Tab::Capture => 1,
            Tab::Merge => 2,
            Tab::Settings => 3,
        }
    }

    /// Get a tab from its index.
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// Get the tab that owns a given route.
    pub fn from_route(route: &Route) -> Option<Self> {
        match route {
            Route::Library => Some(Tab::Library),
            Route::Capture => Some(Tab::Capture),
            Route::Merge => Some(Tab::Merge),
            Route::Settings => Some(Tab::Settings),
            _ => None,
        }
    }
}

/// Tab bar state — tracks the active tab and per-tab badges.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TabBarState {
    active: Tab,
    /// Badge counts per tab (e.g., active merge jobs on Merge tab).
    badges: [u32; 4],
    /// Whether each tab has been visited at least once.
    visited: [bool; 4],
}

impl TabBarState {
    pub fn new() -> Self {
        Self {
            active: Tab::Library,
            badges: [0; 4],
            visited: [true, false, false, false],
        }
    }

    /// Get the active tab.
    pub fn active(&self) -> Tab {
        self.active
    }

    /// Switch to a different tab.
    pub fn switch_to(&mut self, tab: Tab) {
        self.active = tab;
        self.visited[tab.index()] = true;
    }

    /// Set the badge count for a tab.
    pub fn set_badge(&mut self, tab: Tab, count: u32) {
        self.badges[tab.index()] = count;
    }

    /// Get the badge count for a tab.
    pub fn badge(&self, tab: Tab) -> u32 {
        self.badges[tab.index()]
    }

    /// Clear the badge for a tab.
    pub fn clear_badge(&mut self, tab: Tab) {
        self.badges[tab.index()] = 0;
    }

    /// Check if a tab has been visited.
    pub fn is_visited(&self, tab: Tab) -> bool {
        self.visited[tab.index()]
    }

    /// Get the next tab (for swipe navigation).
    pub fn next(&self) -> Tab {
        Tab::from_index((self.active.index() + 1) % 4).unwrap_or(Tab::Library)
    }

    /// Get the previous tab (for swipe navigation).
    pub fn previous(&self) -> Tab {
        let idx = self.active.index();
        Tab::from_index(if idx == 0 { 3 } else { idx - 1 }).unwrap_or(Tab::Library)
    }
}

impl Default for TabBarState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_properties() {
        assert_eq!(Tab::Library.label(), "Library");
        assert_eq!(Tab::Capture.icon_name(), "camera_alt");
        assert_eq!(Tab::Library.index(), 0);
        assert_eq!(Tab::Settings.index(), 3);
    }

    #[test]
    fn test_tab_from_route() {
        assert_eq!(Tab::from_route(&Route::Library), Some(Tab::Library));
        assert_eq!(Tab::from_route(&Route::Capture), Some(Tab::Capture));
        assert_eq!(Tab::from_route(&Route::Develop), None);
    }

    #[test]
    fn test_tab_bar_state() {
        let mut state = TabBarState::new();
        assert_eq!(state.active(), Tab::Library);
        assert!(state.is_visited(Tab::Library));
        assert!(!state.is_visited(Tab::Capture));

        state.switch_to(Tab::Capture);
        assert_eq!(state.active(), Tab::Capture);
        assert!(state.is_visited(Tab::Capture));
    }

    #[test]
    fn test_tab_badges() {
        let mut state = TabBarState::new();
        state.set_badge(Tab::Merge, 3);
        assert_eq!(state.badge(Tab::Merge), 3);
        assert_eq!(state.badge(Tab::Library), 0);

        state.clear_badge(Tab::Merge);
        assert_eq!(state.badge(Tab::Merge), 0);
    }

    #[test]
    fn test_tab_navigation() {
        let mut state = TabBarState::new();
        assert_eq!(state.next(), Tab::Capture);
        assert_eq!(state.previous(), Tab::Settings);

        state.switch_to(Tab::Settings);
        assert_eq!(state.next(), Tab::Library);
        assert_eq!(state.previous(), Tab::Merge);
    }

    #[test]
    fn test_tab_from_index() {
        assert_eq!(Tab::from_index(0), Some(Tab::Library));
        assert_eq!(Tab::from_index(3), Some(Tab::Settings));
        assert_eq!(Tab::from_index(4), None);
    }
}
