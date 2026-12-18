//! Shared UI component library for Pictrix.
//!
//! Provides egui-based components styled entirely through the design token system.
//! All components accept a `&dyn TokenProvider` for theme-aware rendering,
//! ensuring consistent appearance across iOS and Android while respecting
//! platform-specific metrics.
//!
//! ## Component categories
//!
//! - **Base components** ([`button`], [`card`], [`slider`], [`toggle`], [`dialog`]):
//!   General-purpose UI primitives used throughout the app.
//! - **Photo components** ([`photo`]): Domain-specific components for photo
//!   editing (histogram, exposure slider, focus peaking overlay).
//! - **Stacking components** ([`stacking`]): Components for computational
//!   photography stacking workflows (bracket selector, stack progress,
//!   fusion preview).

pub mod button;
pub mod card;
pub mod dialog;
pub mod photo;
pub mod slider;
pub mod stacking;
pub mod theme;
pub mod toggle;

pub use theme::ComponentContext;
