# Delta for Burst Super-Resolution Stacking

## Purpose

Defines the burst super-resolution stacking capability — merging multiple
handheld frames with sub-pixel registration to produce higher-resolution
images with reduced noise.

## ADDED Requirements

### Requirement: Burst Capture
The system SHALL capture a rapid burst of frames for super-resolution processing.

#### Scenario: Burst capture
- GIVEN the user selects burst/super-resolution mode
- WHEN the shutter is pressed
- THEN 8-16 frames are captured in rapid succession
- AND each frame is saved as RAW

### Requirement: Sub-Pixel Registration
The system SHALL register burst frames with sub-pixel accuracy.

#### Scenario: Handheld burst registration
- GIVEN 12 handheld burst frames with natural hand tremor
- WHEN registration runs
- THEN sub-pixel shifts between frames are detected
- AND shifts are accurate to at least 0.1 pixel

### Requirement: Super-Resolution Reconstruction
The system SHALL reconstruct a higher-resolution image by combining
sub-pixel-shifted samples from all burst frames.

#### Scenario: 2x super-resolution
- GIVEN 12 burst frames with sub-pixel shifts
- WHEN super-resolution reconstruction runs at 2x scale
- THEN the output has 2x the linear resolution of the sensor
- AND fine detail exceeds any single frame
- AND noise is reduced through temporal averaging

### Requirement: Noise Reduction Through Stacking
The system SHALL reduce noise by averaging corresponding samples across
burst frames.

#### Scenario: High-ISO burst
- GIVEN a high-ISO burst with significant per-frame noise
- WHEN super-resolution reconstruction runs
- THEN noise is reduced by approximately sqrt(N) where N is frame count
- AND fine detail is preserved

### Requirement: GPU Acceleration
The system SHALL accelerate super-resolution reconstruction using GPU
compute shaders.

#### Scenario: GPU-accelerated reconstruction
- GIVEN burst frames uploaded as GPU textures
- WHEN GPU super-resolution runs
- THEN sub-pixel shift-and-add runs as a WGSL compute shader
- AND only the final result is read back to CPU
