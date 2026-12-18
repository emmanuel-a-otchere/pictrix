# Delta for Night Mode Stacking

## Purpose

Defines the night mode stacking capability — aligning and merging multiple
long-exposure frames for low-light photography with star trail removal.

## ADDED Requirements

### Requirement: Night Burst Capture
The system SHALL capture multiple long-exposure frames for night mode stacking.

#### Scenario: Night mode capture
- GIVEN the user selects night mode
- WHEN the shutter is pressed
- THEN 4-8 long-exposure frames are captured sequentially
- AND each frame has an exposure time of 1-30 seconds

### Requirement: Temporal Noise Reduction
The system SHALL reduce noise by averaging aligned frames.

#### Scenario: High-ISO night stacking
- GIVEN 8 night frames at ISO 3200
- WHEN temporal stacking runs
- THEN noise is reduced by approximately sqrt(8) = 2.8x
- AND fine detail (stars, lights) is preserved

### Requirement: Star Trail Detection
The system SHALL detect star trails caused by Earth's rotation during
long exposures and optionally remove them.

#### Scenario: Star trail removal
- GIVEN night frames with visible star trails
- WHEN star trail removal is enabled
- THEN trails are detected by comparing star positions across frames
- AND trailing is minimized in the stacked output

### Requirement: Hot Pixel Suppression
The system SHALL detect and suppress hot pixels using temporal consistency
across frames.

#### Scenario: Hot pixel removal
- GIVEN night frames with hot pixels at fixed sensor positions
- WHEN stacking runs
- THEN hot pixels are identified as outliers across frames
- AND hot pixels are replaced with temporal median values

### Requirement: Stability Guidance
The system SHALL provide real-time stability guidance during night capture.

#### Scenario: Stability warning
- GIVEN the device is moving during a long exposure
- WHEN stability monitoring is active
- THEN a warning is displayed
- AND the user is advised to use a tripod
