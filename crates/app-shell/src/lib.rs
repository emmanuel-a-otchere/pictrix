//! Application shell — navigation stack, tab management, and route resolution.
//!
//! This crate is presentation-independent: it defines the navigation structure,
//! screen routes, and state preservation logic without any UI framework dependency.
//! The `mobile-ui` crate consumes this shell to render screens with egui.
//!
//! ## Architecture
//!
//! - [`route`] — Screen route definitions and route resolution
//! - [`nav`] — Navigation stack with push/pop/modal presentation
//! - [`tab`] — Main tab bar state (Library, Capture, Merge, Settings)
//! - [`state`] — Per-screen state preservation and restoration

pub mod nav;
pub mod route;
pub mod state;
pub mod tab;

pub use nav::{NavAction, NavStack, PresentationStyle};
pub use route::{Route, RouteArgs};
pub use state::ScreenState;
pub use tab::{Tab, TabBarState};
