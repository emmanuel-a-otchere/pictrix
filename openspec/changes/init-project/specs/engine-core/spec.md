# Delta for Engine Core Specification

## ADDED Requirements


## Purpose

Defines the core engine crate (`mobile-core`) — image data models, color mathematics,
RAW decoding, sidecar format, and the processing pipeline module system. This crate
has no dependencies on GPU, AI, UI, or FFI crates.



### Requirement: Crate Independence
`mobile-core` SHALL NOT depend on any other project crate (GPU, AI, UI, FFI).
It MAY depend only on std, serde, image decoding crates, and math crates.

#### Scenario: Dependency verification
- GIVEN the `mobile-core` crate
- WHEN `cargo tree -p mobile-core` is run
- THEN no `mobile-gpu`, `mobile-ai`, `mobile-ui`, `mobile-ffi`, or `design-*` crates appear
- AND `cargo xtask arch-check` passes

### Requirement: Pipeline Module Ownership
Each processing pipeline module SHALL have a single clear ownership domain.
Modules SHALL be organized under `mobile-core/src/pipeline/` following the
existing CalibRaw module structure.

#### Scenario: Adding a new pipeline module
- GIVEN a new image processing algorithm
- WHEN it is added as a module under `pipeline/`
- THEN it has a single `.rs` file (or directory for complex modules)
- AND it is exported from `pipeline/mod.rs`
- AND it does not depend on GPU or UI crates

### Requirement: RAW Decoding Abstraction
The engine SHALL support RAW decoding through LibRaw and Rawler, with a unified
`LoadedRaw` interface that abstracts the decoding backend.

#### Scenario: Loading a RAW file
- GIVEN a RAW file from a supported camera
- WHEN `load_raw_file()` is called
- THEN LibRaw attempts decode first
- AND if LibRaw fails, Rawler is tried as fallback
- AND the result is a `LoadedRaw` with `SensorSamples`

#### Scenario: Unsupported format
- GIVEN a RAW file from an unsupported camera
- WHEN `load_raw_file()` is called
- THEN a `RefusedFormat` error is returned
- AND the error identifies the unsupported format

### Requirement: Sidecar Format
All non-destructive edits SHALL be persisted as `.pictrix` JSON sidecar files
beside the original photo. The sidecar format SHALL be backward-compatible
through a migration system.

#### Scenario: Saving edits
- GIVEN a photo with exposure and color adjustments
- WHEN the user saves
- THEN a `.pictrix` JSON sidecar is written beside the photo
- AND the original photo file is not modified

#### Scenario: Loading legacy sidecar
- GIVEN a `.pictrix` sidecar from an older app version
- WHEN the sidecar is loaded
- THEN migrations are applied automatically
- AND the edit is loaded in the current format
- AND `LoadedSidecar::migrated` is set to true

### Requirement: Color Math Library
The engine SHALL provide a comprehensive color mathematics library including
color space conversions, white balance, tone mapping, and color grading operations.
All color math SHALL operate in linear space unless explicitly documented otherwise.

#### Scenario: Color space conversion
- GIVEN a color in camera RGB space
- WHEN converted to working Rec.2020 space
- THEN the conversion uses the camera's color matrix
- AND the result is in linear Rec.2020

### Requirement: Stacking Module Framework
The engine SHALL provide a unified stacking framework under `pipeline/stack/`
that defines common traits for all stacking operations (HDR, focus stack,
panorama, burst, night).

#### Scenario: Adding a new stack type
- GIVEN a new stacking algorithm
- WHEN it implements the `StackOperation` trait
- THEN it is registered in the stack registry
- AND it can be invoked through the unified stacking interface
- AND it reports its `StackKind` for UI classification

### Requirement: Alignment Module
The engine SHALL provide a shared homography-based alignment module used by
HDR merge, focus stacking, and panorama stitching.

#### Scenario: Aligning bracket frames
- GIVEN multiple exposure bracket frames of the same scene
- WHEN alignment is performed
- THEN a homography is estimated coarse-to-fine using Lucas-Kanade refinement
- AND the alignment accounts for exposure differences
- AND implausible alignments are rejected

## Stack

| Component | Technology |
|---|---|
| Language | Rust 1.95+ |
| RAW decoding | LibRaw (pinned master), Rawler 0.8.0 |
| Image I/O | `image` crate (PNG, JPEG, TIFF) |
| Serialization | `serde`, `serde_json` |
| Parallelism | `rayon` |
| Error handling | `anyhow`, `thiserror` |
| Math | Custom `matrix.rs`, `color_math.rs` |
| Lens correction | Lensfun (pinned master) |

## Module Map

| Module | Responsibility |
|---|---|
| `alignment.rs` | Homography registration (shared by all stacking) |
| `basicadj.rs` | Exposure, white balance, contrast, saturation |
| `calibration.rs` | Primary calibration |
| `chromatic_aberration.rs` | Lateral CA removal |
| `color_profile.rs` | DCP camera profiles |
| `focus_stack.rs` | Multi-focal stacking (Laplacian pyramid) |
| `geometry.rs` | Crop, rotate, perspective correction |
| `hdr.rs` | Multi-exposure stacking (HDR merge) |
| `lens_correction.rs` | Lens distortion correction |
| `lensfun.rs` | Lensfun database integration |
| `masks.rs` + `masks/` | Mask system (brush, gradient, radial, AI) |
| `noise.rs` | Noise reduction |
| `panorama/` | Panorama stitching (12 submodules) |
| `pyramid.rs` | Laplacian/Gaussian pyramids |
| `raw_loader.rs` + `raw_loader/` | RAW decoding (LibRaw/Rawler) |
| `remove.rs` | AI object removal |
| `sigmoid.rs` | Sigmoid tone mapping |
| `stack/` | Unified stacking framework (NEW) |
| `capture/` | Capture configuration types (NEW) |
| `guided/` | Guided capture assistance (NEW) |
