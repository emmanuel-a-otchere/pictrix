# Delta for HDR Stacking

## Purpose

Defines the multi-exposure (HDR) stacking capability — merging bracketed
exposures into a single extended dynamic range image.

## ADDED Requirements

### Requirement: Exposure Bracket Merge
The system SHALL merge multiple bracketed RAW exposures into a single
floating-point master with extended dynamic range.

#### Scenario: Three-frame bracket merge
- GIVEN three RAW frames at -2EV, 0EV, +2EV
- WHEN HDR merge is performed
- THEN a single float32 TIFF master is produced
- AND the master preserves highlight detail from the -2EV frame
- AND the master preserves shadow detail from the +2EV frame

### Requirement: Frame Alignment
The system SHALL align all bracket frames to a reference frame before merging.

#### Scenario: Handheld bracket alignment
- GIVEN handheld bracket frames with slight camera movement
- WHEN HDR merge is performed with auto-align enabled
- THEN frames are aligned to the reference frame
- AND misalignment artifacts are minimized

### Requirement: Deghosting
The system SHALL detect and suppress moving subjects between bracket frames.

#### Scenario: Moving person in bracket
- GIVEN a bracket where a person moved between frames
- WHEN HDR merge is performed with deghosting enabled
- THEN the moving person is detected block-by-block
- AND the moving regions fade out from non-reference frames

### Requirement: Saturation Envelope Weighting
The system SHALL weight each frame's contribution using a smooth saturation
envelope — frames fade out before clipping.

#### Scenario: Highlight transition
- GIVEN a pixel that is well-exposed in the -2EV frame and clipped in the 0EV frame
- WHEN HDR merge is performed
- THEN the -2EV frame contributes fully
- AND the 0EV frame's contribution smoothly fades to zero near clipping

### Requirement: Bracket Detection
The system SHALL automatically detect exposure bracket groups from a photo
selection by analyzing EXIF metadata.

#### Scenario: Auto-detecting a bracket
- GIVEN 5 selected photos with exposures at -2, -1, 0, +1, +2 EV
- WHEN bracket detection runs
- THEN the photos are grouped as a single 5-frame bracket
- AND the center exposure (0EV) is identified as the reference
