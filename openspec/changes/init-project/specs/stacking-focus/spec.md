# Delta for Focus Stacking Specification

## ADDED Requirements


## Purpose

Defines the multi-focal (focus) stacking capability — fusing frames focused at
different distances into one image that is sharp throughout. Reuses CalibRaw's
existing `focus_stack.rs` Laplacian pyramid pipeline with mobile-specific
enhancements for focus bracket capture and depth estimation.



### Requirement: Laplacian Pyramid Fusion
The system SHALL fuse focus bracket frames using Laplacian pyramid decomposition.
Each detail coefficient SHALL be taken from the frame with the highest salience
(sharpness) at that level and position.

#### Scenario: Two-frame focus stack
- GIVEN two frames — one focused on the foreground, one on the background
- WHEN focus stacking is performed
- THEN foreground details come from the foreground-focused frame
- AND background details come from the background-focused frame
- AND the result is sharp throughout the entire frame

#### Scenario: Multi-frame focus stack
- GIVEN five frames at different focus distances
- WHEN focus stacking is performed
- THEN each pyramid level picks the sharpest frame at each position
- AND the base level is averaged across all frames
- AND the result has extended depth of field

### Requirement: Frame Alignment
The system SHALL align all focus bracket frames to a reference frame (middle focus
distance) before fusion. Alignment SHALL handle focus breathing.

#### Scenario: Focus breathing compensation
- GIVEN frames with significant focus breathing (focal length changes with focus)
- WHEN focus stacking is performed
- THEN frames are aligned using homography registration
- AND focus breathing distortion is compensated
- AND edge artifacts are minimized

### Requirement: Salience-Based Selection
The system SHALL compute per-pixel salience (local contrast energy) for each frame
at each pyramid level. The frame with highest salience SHALL contribute the detail
coefficient at that position.

#### Scenario: Sharp vs. blurred region
- GIVEN a region that is sharp in frame A and blurred in frame B
- WHEN salience is computed
- THEN frame A has higher salience in that region
- AND frame A's detail coefficient is selected
- AND frame B's blurred detail does not average into the result

### Requirement: Ringing Suppression
The system SHALL suppress pyramid ringing artifacts at frame transition boundaries
by limiting each pixel's luminance to the range measured across all frames.

#### Scenario: Transition boundary
- GIVEN a boundary where the selected frame switches from A to B
- WHEN the pyramid is collapsed
- THEN luminance is clamped to the min/max range measured across frames
- AND no ringing halo appears at the boundary

### Requirement: Cube-Root Encoding
The system SHALL fuse frames as cube-root encoded linear camera RGB — a roughly
perceptual scale that keeps pyramid ringing small in shadows.

#### Scenario: Shadow detail preservation
- GIVEN frames with detail in deep shadows
- WHEN focus stacking is performed
- THEN cube-root encoding prevents shadow ringing
- AND shadow detail is preserved without artifacts

### Requirement: Focus Bracket Detection
The system SHALL automatically detect focus bracket groups from a photo selection
by analyzing focus distance metadata.

#### Scenario: Auto-detecting a focus bracket
- GIVEN 5 selected photos with progressively different focus distances
- WHEN focus bracket detection runs
- THEN the photos are grouped as a single focus bracket
- AND frames are ordered by focus distance

### Requirement: Depth Map Estimation (NEW)
The system SHALL estimate a depth map from the focus stack — identifying which
frame is sharpest at each pixel to infer scene depth.

#### Scenario: Depth map generation
- GIVEN a completed focus stack with per-pixel salience data
- WHEN depth estimation runs
- THEN a depth map is produced
- AND nearer objects (sharp in near-focused frames) have lower depth values
- AND farther objects (sharp in far-focused frames) have higher depth values

#### Scenario: Depth map for effects
- GIVEN a depth map from focus stacking
- WHEN a depth-based effect (fog, relight) is applied
- THEN the effect uses the focus-stack depth map
- AND no separate AI depth estimation is needed

### Requirement: Focus Peaking During Capture (NEW)
The system SHALL provide focus peaking overlay during manual focus bracket capture,
highlighting in-focus edges in real-time.

#### Scenario: Manual focus with peaking
- GIVEN the user is manually adjusting focus for a bracket
- WHEN focus peaking is enabled
- THEN in-focus edges are highlighted with a colored overlay
- AND the overlay updates in real-time as focus changes

### Requirement: Merge Output Format
The merged focus stack master SHALL be saved as a floating-point TIFF in linear
Rec.2020 color space.

#### Scenario: Saving merged output
- GIVEN a completed focus stack
- WHEN the result is saved
- THEN a float32 TIFF file is written
- AND the file has an embedded linear Rec.2020 ICC profile

## Stack

| Component | Technology | Module |
|---|---|---|
| Pyramid fusion | CPU (rayon parallel) | `mobile-core/src/pipeline/focus_stack.rs` |
| Pyramid decomposition | Custom `Plane<T>` type | `mobile-core/src/pipeline/pyramid.rs` |
| GPU acceleration | wgpu compute shaders | `mobile-gpu/src/pipeline/focus_stack.rs` |
| Alignment | Homography (Lucas-Kanade) | `mobile-core/src/pipeline/alignment.rs` |
| Saliency maps (NEW) | CPU + GPU | `mobile-core/src/pipeline/stack/saliency.rs` |
| Depth estimation (NEW) | CPU | `mobile-core/src/pipeline/stack/depth_from_focus.rs` |
| Focus peaking (NEW) | GPU shader | `mobile-gpu/src/shaders/stack/focus_peaking.wgsl` |
| Bracket detection (NEW) | EXIF analysis | `mobile-core/src/pipeline/stack/focus_bracket.rs` |

## Algorithm Reference

- **Pyramid fusion**: Burt & Adelson's multiresolution spline
- **Salience**: Burt & Kolczynski, "Enhanced image capture through fusion", 1993
- **Selection rule**: Maximum-magnitude rule of wavelet stackers (focus-stack by Petteri Aimonen, MIT license)
- **Encoding**: Cube-root encoded linear camera RGB for perceptual uniformity
