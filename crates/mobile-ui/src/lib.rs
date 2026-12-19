//! egui-based UI screens for Pictrix.
//!
//! This crate consumes:
//! - `app-shell` for navigation state and route resolution
//! - `mobile-app` for application state and services
//! - `design-components` for themed UI components
//! - `design-tokens` for styling
//!
//! Each screen is a module that renders its UI and dispatches navigation
//! actions back to the app-shell.

pub mod app;
pub mod preview;
pub mod screens;

pub use app::MobileApp;
