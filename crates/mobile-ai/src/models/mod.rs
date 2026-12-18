//! AI model implementations.
//!
//! Each submodule implements a specific AI-powered feature:
//! - [`denoise`] — Greycard AI denoising
//! - [`stack`] — AI-assisted stacking (ghost detection, alignment)
//! - [`capture`] — AI-assisted capture (scene detection)
//! - [`object`] — Subject masking and object selection
//! - [`remove`] — AI object removal (LaMa inpainting)

pub mod capture;
pub mod denoise;
pub mod object;
pub mod remove;
pub mod stack;
