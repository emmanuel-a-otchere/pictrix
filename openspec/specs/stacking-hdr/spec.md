# HDR Stacking Specification

## Purpose

Defines the multi-exposure (HDR) stacking capability — merging bracketed exposures
into a single extended dynamic range image. Reuses CalibRaw's existing `hdr.rs`
pipeline with mobile-specific enhancements for bracket capture and ghost handling.

## Requirements

### Requirement: Exposure Bracket Merge
The system SHALL merge multiple bracketed RAW exposures into a single
floating-point master with extended dynamic range. The merge SHALL operate
in linear camera RGB space without tone mapping or clamping.

#### Scenario: Three-frame bracket merge
- GIVEN three RAW frames at -2EV, 0EV, +2EV
- WHEN HDR merge is performed
- THEN a single float32 TIFF master is produced
- AND the master preserves highlight detail from the -2EV frame
- AND the master preserves shadow detail from the +2EV frame
- AND the master is in linear Rec.2020 color space

#### Scenario: Five-frame bracket merge
- GIVEN five RAW frames at -4EV, -2EV, 0EV, +2EV, +4EV
- WHEN HDR merge is performed
- THEN a single float32 TIFF master is produced
- AND the dynamic range exceeds any single frame

### Requirement: Frame Alignment
The system SHALL align all bracket frames to a reference frame (middle exposure)
before merging. Alignment SHALL use homography-based registration.

#### Scenario: Handheld bracket alignment
- GIVEN handheld bracket frames with slight camera movement
- WHEN HDR merge is performed with auto-align enabled
- THEN frames are aligned to the reference frame
- AND misalignment artifacts are minimized

#### Scenario: Tripod bracket (no alignment needed)
- GIVEN tripod-mounted bracket frames with no movement
- WHEN HDR merge is performed with auto-align disabled
- THEN frames are merged without alignment processing
- AND merge completes faster

### Requirement: Deghosting
The system SHALL detect and suppress moving subjects (ghosts) between bracket
frames. Deghosting SHALL be optional and use block-based motion detection.

#### Scenario: Moving person in bracket
- GIVEN a bracket where a person moved between frames
- WHEN HDR merge is performed with deghosting enabled
- THEN the moving person is detected block-by-block
- AND the moving regions fade out from non-reference frames
- AND the reference frame's person is preserved

#### Scenario: Static scene (no ghosts)
- GIVEN a bracket of a static landscape
- WHEN HDR merge is performed with deghosting enabled
- THEN no regions are suppressed
- AND the merge is identical to deghosting-disabled output

### Requirement: Exposure Ratio Measurement
The system SHALL measure the actual exposure ratio between frames from
well-exposed pixels, rather than relying solely on metadata. This compensates
for imprecise shutter/aperture metadata.

#### Scenario: Imprecise metadata
- GIVEN bracket frames where EXIF exposure values are slightly inaccurate
- WHEN HDR merge is performed
- THEN the actual exposure ratio is measured from pixel data
- AND no brightness step appears where one frame takes over from another

### Requirement: Saturation Envelope Weighting
The system SHALL weight each frame's contribution using a smooth saturation
envelope — frames fade out before clipping rather than switching off at a threshold.

#### Scenario: Highlight transition
- GIVEN a pixel that is well-exposed in the -2EV frame and clipped in the 0EV frame
- WHEN HDR merge is performed
- THEN the -2EV frame contributes fully
- AND the 0EV frame's contribution smoothly fades to zero near clipping
- AND no hard transition artifact appears

### Requirement: Bracket Detection
The system SHALL automatically detect exposure bracket groups from a photo
selection by analyzing EXIF metadata (shutter speed, ISO, aperture).

#### Scenario: Auto-detecting a bracket
- GIVEN 5 selected photos with exposures at -2, -1, 0, +1, +2 EV
- WHEN bracket detection runs
- THEN the photos are grouped as a single 5-frame bracket
- AND the center exposure (0EV) is identified as the reference

#### Scenario: Non-bracket selection
- GIVEN 3 selected photos with unrelated exposures
- WHEN bracket detection runs
- THEN the photos are not grouped as a bracket
- AND the user is informed that the selection is not a valid bracket

### Requirement: Merge Output Format
The merged HDR master SHALL be saved as a floating-point TIFF in linear
Rec.2020 color space with an embedded ICC profile.

#### Scenario: Saving merged output
- GIVEN a completed HDR merge
- WHEN the result is saved
- THEN a float32 TIFF file is written
- AND the file has an embedded linear Rec.2020 ICC profile
- AND the file can be reopened in the app as a scene-referred image

### Requirement: AI Denoise Integration
The system MAY optionally apply AI denoise to each source frame before merging.

#### Scenario: AI-denoised bracket merge
- GIVEN a high-ISO bracket with noisy frames
- WHEN HDR merge is performed with AI denoise enabled
- THEN each frame is denoised before merging
- AND the merged result has lower noise than a non-denoised merge

## Stack

| Component | Technology | Module |
|---|---|---|
| Accumulation | CPU (rayon parallel) | `mobile-core/src/pipeline/hdr.rs` |
| GPU acceleration | wgpu compute shaders | `mobile-gpu/src/pipeline/hdr.rs` |
| Alignment | Homography (Lucas-Kanade) | `mobile-core/src/pipeline/alignment.rs` |
| Deghosting | Block-based motion detection | `mobile-core/src/pipeline/hdr.rs` |
| AI denoise (optional) | Greycard ONNX model | `mobile-ai/src/models/denoise/` |
| Bracket detection (NEW) | EXIF analysis | `mobile-core/src/pipeline/stack/bracket.rs` |
| AI ghost detection (NEW) | Segmentation model | `mobile-ai/src/models/stack/ghost_detect.rs` |

## Algorithm Reference

- **Weighting**: darktable's RAW HDR merge (`src/control/jobs/control_jobs.c`, release 5.6.0, GPL-3.0-or-later)
- **Deghosting**: HDR+ (Hasinoff et al., "Burst photography for high dynamic range and low-light imaging on mobile cameras", 2016)
- **Exposure ratio**: HDRMerge approach — median luminance ratio over well-exposed pixels
