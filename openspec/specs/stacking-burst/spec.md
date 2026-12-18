# Burst / Super-Resolution Stacking Specification

## Purpose

Defines the burst super-resolution stacking capability (NEW) — merging multiple
handheld frames with sub-pixel registration to produce an image at higher
resolution than the sensor's native resolution, with reduced noise through
temporal averaging.

## Requirements

### Requirement: Burst Capture
The system SHALL capture a rapid burst of frames (typically 8-16) at the
sensor's native resolution for super-resolution processing.

#### Scenario: Burst capture
- GIVEN the user selects burst/super-resolution mode
- WHEN the shutter is pressed
- THEN 8-16 frames are captured in rapid succession
- AND each frame is saved as RAW
- AND capture completes within 1-2 seconds

### Requirement: Sub-Pixel Registration
The system SHALL register burst frames with sub-pixel accuracy, detecting
natural hand tremor as the source of sub-pixel shifts.

#### Scenario: Handheld burst registration
- GIVEN 12 handheld burst frames with natural hand tremor
- WHEN registration runs
- THEN sub-pixel shifts between frames are detected
- AND shifts are accurate to at least 0.1 pixel
- AND frames are ordered by shift magnitude

### Requirement: Super-Resolution Reconstruction
The system SHALL reconstruct a higher-resolution image by combining
sub-pixel-shifted samples from all burst frames.

#### Scenario: 2x super-resolution
- GIVEN 12 burst frames with sub-pixel shifts
- WHEN super-resolution reconstruction runs at 2x scale
- THEN the output has 2x the linear resolution of the sensor
- AND fine detail exceeds any single frame
- AND noise is reduced through temporal averaging

#### Scenario: 4x super-resolution
- GIVEN 16 burst frames with sufficient sub-pixel diversity
- WHEN super-resolution reconstruction runs at 4x scale
- THEN the output has 4x the linear resolution
- AND the reconstruction is stable without artifacts

### Requirement: Noise Reduction Through Stacking
The system SHALL reduce noise by averaging corresponding samples across
burst frames, improving signal-to-noise ratio.

#### Scenario: High-ISO burst
- GIVEN a high-ISO burst with significant per-frame noise
- WHEN super-resolution reconstruction runs
- THEN noise is reduced by approximately sqrt(N) where N is frame count
- AND fine detail is preserved

### Requirement: Motion Artifact Handling
The system SHALL detect and handle subject motion during burst capture,
excluding or weighting down frames with excessive motion in specific regions.

#### Scenario: Moving subject in burst
- GIVEN a burst where a person moved during capture
- WHEN super-resolution reconstruction runs
- THEN motion is detected in the affected region
- AND frames with motion are down-weighted in that region
- AND the static background is reconstructed at full quality

### Requirement: GPU Acceleration
The system SHALL accelerate super-resolution reconstruction using GPU
compute shaders for sub-pixel accumulation and upsampling.

#### Scenario: GPU-accelerated reconstruction
- GIVEN burst frames uploaded as GPU textures
- WHEN GPU super-resolution runs
- THEN sub-pixel shift-and-add runs as a WGSL compute shader
- AND Lanczos upsampling runs on GPU
- AND only the final result is read back to CPU

### Requirement: Merge Output Format
The super-resolution master SHALL be saved as a floating-point TIFF in
linear Rec.2020 color space.

#### Scenario: Saving super-resolution output
- GIVEN a completed super-resolution reconstruction
- WHEN the result is saved
- THEN a float32 TIFF is written at the upscaled resolution
- AND the file has an embedded linear Rec.2020 ICC profile

## Stack

| Component | Technology | Module |
|---|---|---|
| Registration | Sub-pixel homography | `mobile-core/src/pipeline/stack/super_res.rs` (NEW) |
| Reconstruction | Shift-and-add + Lanczos | `mobile-core/src/pipeline/stack/super_res.rs` (NEW) |
| GPU acceleration | WGSL compute shaders | `mobile-gpu/src/pipeline/stack/burst_merge.rs` (NEW) |
| GPU shader | Sub-pixel accumulation | `mobile-gpu/src/shaders/stack/super_res.wgsl` (NEW) |
| Motion detection | Block-based differencing | `mobile-core/src/pipeline/stack/super_res.rs` (NEW) |
| Capture config | Burst parameters | `mobile-core/src/pipeline/capture/burst_config.rs` (NEW) |

## Algorithm Reference

- **Super-resolution**: Shift-and-add with sub-pixel registration (Millert & Besl style)
- **Upsampling**: Lanczos resampling (shared with export pipeline)
- **Noise model**: Temporal averaging with sqrt(N) SNR improvement
