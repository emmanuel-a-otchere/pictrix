# Delta for Panorama Capture Specification

## ADDED Requirements


## Purpose

Defines the guided panorama capture capability — helping users capture
overlapping frames for panorama stitching with real-time guidance,
overlap detection, and optional auto-trigger.



### Requirement: Guided Capture Mode
The system SHALL provide a guided panorama capture mode that shows
real-time overlap between the current camera view and previously
captured frames.

#### Scenario: Starting guided capture
- GIVEN the user selects panorama mode
- WHEN guided capture starts
- THEN the camera preview is shown with an overlap indicator
- AND direction arrows guide the user to pan
- AND the first frame is captured automatically or on shutter press

### Requirement: Overlap Detection
The system SHALL detect the overlap percentage between the current
camera view and the previously captured frame in real-time.

#### Scenario: Sufficient overlap detected
- GIVEN a previous frame has been captured
- WHEN the camera is panned to achieve 30% overlap
- THEN the overlap indicator shows "30% overlap"
- AND the indicator turns green (sufficient)
- AND auto-trigger fires (if enabled)

#### Scenario: Insufficient overlap
- GIVEN a previous frame has been captured
- WHEN the camera is panned too far (10% overlap)
- THEN the overlap indicator shows "10% overlap"
- AND the indicator turns red (insufficient)
- AND auto-trigger does not fire

### Requirement: Direction Guidance
The system SHALL detect the intended capture direction (horizontal,
vertical, grid) and provide appropriate guidance arrows.

#### Scenario: Horizontal panorama
- GIVEN the user starts panning horizontally
- WHEN direction is detected as horizontal
- THEN left/right arrows are shown
- AND the overlap grid is oriented horizontally

#### Scenario: Vertical panorama
- GIVEN the user starts panning vertically
- WHEN direction is detected as vertical
- THEN up/down arrows are shown
- AND the overlap grid is oriented vertically

### Requirement: Auto-Trigger
The system SHALL optionally auto-capture the next frame when sufficient
overlap is detected, without requiring the user to press the shutter.

#### Scenario: Auto-trigger enabled
- GIVEN auto-trigger is enabled
- WHEN sufficient overlap is maintained for 0.5 seconds
- THEN the next frame is captured automatically
- AND a haptic/visual confirmation is given
- AND the overlap indicator resets for the next frame

### Requirement: Gyroscope Assistance
The system SHALL use gyroscope data to assist panorama capture by
providing rotation priors and leveling guidance.

#### Scenario: Gyro-assisted leveling
- GIVEN a device with gyroscope
- WHEN panorama capture is active
- THEN the horizon level is displayed
- AND roll/pitch offset is shown in real-time
- AND gyro rotation data is attached to each captured frame

#### Scenario: Gyro rotation priors
- GIVEN gyro data attached to captured frames
- WHEN panorama solving runs
- THEN gyro rotation is used as a prior for camera orientation
- AND solving converges faster and more accurately

### Requirement: Level Indicator
The system SHALL display a horizon level indicator during panorama
capture to help users keep the camera level.

#### Scenario: Level guidance
- GIVEN the camera is tilted 5 degrees
- WHEN the level indicator is visible
- THEN the indicator shows a 5-degree tilt
- AND the indicator turns green when level (within 1 degree)

### Requirement: Frame Review
The system SHALL show thumbnails of all captured frames during
the panorama session, allowing the user to review and delete frames.

#### Scenario: Reviewing captured frames
- GIVEN 5 frames captured in a panorama session
- WHEN the frame strip is shown
- THEN all 5 thumbnails are displayed in order
- AND the user can tap a thumbnail to delete it
- AND the remaining frames are re-indexed

### Requirement: Capture Completion
The system SHALL allow the user to finish the panorama session
and proceed to stitching when enough frames are captured.

#### Scenario: Finishing capture
- GIVEN at least 2 frames captured
- WHEN the user taps "Done"
- THEN the capture session ends
- AND the merge dialog opens with the captured frames pre-selected
- AND panorama stitching can begin

## Stack

| Component | Android | iOS |
|---|---|---|
| Camera API | Camera2 | AVFoundation |
| Gyroscope | `SensorManager.TYPE_GYROSCOPE` | `CMDeviceMotion` |
| Accelerometer | `SensorManager.TYPE_ACCELEROMETER` | `CMAccelerometerData` |
| Overlap detection | `mobile-core/src/pipeline/guided/pano_guide.rs` | Same (shared) |
| Level guide | `mobile-core/src/pipeline/guided/level_guide.rs` | Same (shared) |
| Live preview | `mobile-gpu/src/pipeline/capture/live_pano.rs` | Same (shared) |
| Bridge | JNI (`mobile-ffi/src/android/sensors.rs`) | C ABI (`mobile-ffi/src/ios/sensors.rs`) |
| UI | `mobile-ui/src/ui/shared/capture/pano_view.rs` | Same (shared) |
| Overlay shader | `mobile-gpu/src/shaders/capture/pano_overlay.wgsl` | Same (shared) |
| Level shader | `mobile-gpu/src/shaders/capture/level_indicator.wgsl` | Same (shared) |
