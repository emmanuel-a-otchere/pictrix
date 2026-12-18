# Night Mode Stacking Specification

## Purpose

Defines the night mode stacking capability (NEW) — aligning and merging multiple
long-exposure frames for low-light photography, with star trail detection and
removal, and noise reduction through temporal stacking.

## Requirements

### Requirement: Night Burst Capture
The system SHALL capture multiple long-exposure frames for night mode
stacking, with each frame exposed long enough to gather sufficient light.

#### Scenario: Night mode capture
- GIVEN the user selects night mode
- WHEN the shutter is pressed
- THEN 4-8 long-exposure frames are captured sequentially
- AND each frame has an exposure time of 1-30 seconds
- AND total capture time is shown to the user

### Requirement: Frame Alignment
The system SHALL align night frames to compensate for camera drift
during long exposures.

#### Scenario: Handheld night frames
- GIVEN multiple night frames with slight camera drift
- WHEN alignment runs
- THEN frames are registered using homography estimation
- AND star positions are used as alignment features
- AND the reference frame is the sharpest frame

### Requirement: Temporal Noise Reduction
The system SHALL reduce noise by averaging aligned frames, improving
signal-to-noise ratio proportionally to the square root of frame count.

#### Scenario: High-ISO night stacking
- GIVEN 8 night frames at ISO 3200
- WHEN temporal stacking runs
- THEN noise is reduced by approximately sqrt(8) = 2.8x
- AND fine detail (stars, lights) is preserved
- AND the result is cleaner than any single frame

### Requirement: Star Trail Detection
The system SHALL detect star trails caused by Earth's rotation during
long exposures and optionally remove or minimize them.

#### Scenario: Star trail removal
- GIVEN night frames with visible star trails
- WHEN star trail removal is enabled
- THEN trails are detected by comparing star positions across frames
- AND trailing is minimized in the stacked output
- AND star points are preserved as sharp dots

### Requirement: Hot Pixel Suppression
The system SHALL detect and suppress hot pixels that appear in long
exposures, using temporal consistency across frames.

#### Scenario: Hot pixel removal
- GIVEN night frames with hot pixels at fixed sensor positions
- WHEN stacking runs
- THEN hot pixels are identified as outliers across frames
- AND hot pixels are replaced with temporal median values
- AND real stars (which move between frames) are preserved

### Requirement: GPU Acceleration
The system SHALL accelerate night mode stacking using GPU compute
shaders for alignment, accumulation, and noise reduction.

#### Scenario: GPU-accelerated night stacking
- GIVEN night frames uploaded as GPU textures
- WHEN GPU night stacking runs
- THEN alignment runs as a WGSL compute shader
- AND temporal accumulation runs on GPU
- AND outlier rejection (hot pixels, trails) runs on GPU

### Requirement: Stability Guidance
The system SHALL provide real-time stability guidance during night capture,
warning the user when camera shake would degrade the result.

#### Scenario: Stability warning
- GIVEN the device is moving during a long exposure
- WHEN stability monitoring is active
- THEN a warning is displayed
- AND the stability score decreases
- AND the user is advised to use a tripod

### Requirement: Merge Output Format
The night mode master SHALL be saved as a floating-point TIFF in linear
Rec.2020 color space.

#### Scenario: Saving night mode output
- GIVEN a completed night mode stack
- WHEN the result is saved
- THEN a float32 TIFF is written
- AND the file has an embedded linear Rec.2020 ICC profile

## Stack

| Component | Technology | Module |
|---|---|---|
| Alignment | Homography + star features | `mobile-core/src/pipeline/stack/night.rs` (NEW) |
| Temporal stacking | Weighted average + outlier rejection | `mobile-core/src/pipeline/stack/night.rs` (NEW) |
| Star trail detection | Position tracking across frames | `mobile-core/src/pipeline/stack/night.rs` (NEW) |
| Hot pixel suppression | Temporal median filter | `mobile-core/src/pipeline/stack/night.rs` (NEW) |
| GPU acceleration | WGSL compute shaders | `mobile-gpu/src/pipeline/stack/night_merge.rs` (NEW) |
| GPU shader | Temporal accumulation | `mobile-gpu/src/shaders/stack/night_stack.wgsl` (NEW) |
| Stability guidance | Accelerometer analysis | `mobile-core/src/pipeline/guided/stability_guide.rs` (NEW) |
| Stability shader (NEW) | GPU motion detection | `mobile-gpu/src/shaders/stack/stability.wgsl` (NEW) |
| Capture config | Night mode parameters | `mobile-core/src/pipeline/capture/` (NEW) |

## Algorithm Reference

- **Temporal stacking**: Weighted average with sigma-clipping for outlier rejection
- **Star trail detection**: Feature point tracking across frames
- **Hot pixel suppression**: Temporal median with threshold
- **Noise model**: sqrt(N) SNR improvement through averaging
