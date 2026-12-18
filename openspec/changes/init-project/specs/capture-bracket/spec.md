# Delta for Bracket Capture Specification

## ADDED Requirements


## Purpose

Defines the exposure bracket capture capability — using platform camera APIs
to automatically capture a sequence of frames at different exposure values
for HDR merging.



### Requirement: Automatic Bracket Capture
The system SHALL capture a sequence of frames at configured exposure
compensation values using the platform camera API.

#### Scenario: Three-frame bracket on Android
- GIVEN the user configures a 3-frame bracket at -2/0/+2 EV
- WHEN the shutter is pressed on Android
- THEN Camera2 API captures three frames with `CONTROL_AE_EXPOSURE_COMPENSATION`
- AND each frame is saved as RAW
- AND frames are tagged with their EV offset

#### Scenario: Three-frame bracket on iOS
- GIVEN the user configures a 3-frame bracket at -2/0/+2 EV
- WHEN the shutter is pressed on iOS
- THEN AVFoundation captures three frames with `exposureTargetBias`
- AND each frame is saved as RAW
- AND frames are tagged with their EV offset

### Requirement: Configurable Bracket Parameters
The system SHALL allow the user to configure bracket frame count (3/5/7/9),
EV step size (0.5/1.0/2.0/3.0), and center exposure compensation.

#### Scenario: Custom bracket configuration
- GIVEN the user opens bracket settings
- WHEN the user selects 5 frames at 1.0 EV step
- THEN the bracket preview shows -2/-1/0/+1/+2 EV
- AND the configuration is persisted for future captures

### Requirement: Bracket Preview
The system SHALL show a live preview during bracket capture with a
filmstrip of captured frames and their exposure values.

#### Scenario: During bracket capture
- GIVEN a 5-frame bracket is in progress
- WHEN 3 frames have been captured
- THEN the filmstrip shows 3 thumbnails with EV labels
- AND 2 remaining slots are shown as pending
- AND a progress indicator shows 3/5 complete

### Requirement: RAW Capture
The system SHALL capture frames in RAW format when the device camera
supports RAW capture, falling back to the highest-quality JPEG otherwise.

#### Scenario: RAW-capable device
- GIVEN a device with RAW camera support
- WHEN bracket capture runs
- THEN frames are captured as RAW (DNG on Android, ProRAW on iOS)
- AND full sensor data is available for merging

#### Scenario: Non-RAW device
- GIVEN a device without RAW camera support
- WHEN bracket capture runs
- THEN frames are captured as highest-quality JPEG
- AND a notice informs the user of the format limitation

### Requirement: Capture Cancellation
The system SHALL allow the user to cancel an in-progress bracket capture.
Partially captured frames SHALL be discarded.

#### Scenario: Cancelling mid-bracket
- GIVEN a 5-frame bracket with 2 frames captured
- WHEN the user taps cancel
- THEN capture stops immediately
- AND the 2 captured frames are discarded
- AND no merge is started

### Requirement: Auto-Bracket Suggestion (NEW)
The system MAY use AI scene analysis to suggest optimal bracket parameters
based on the scene's dynamic range.

#### Scenario: High dynamic range scene
- GIVEN a scene with bright sky and dark foreground
- WHEN auto-bracket suggestion runs
- THEN a 5-frame bracket at 2.0 EV step is suggested
- AND the suggestion explains the reasoning

## Stack

| Component | Android | iOS |
|---|---|---|
| Camera API | Camera2 (`android.hardware.camera2`) | AVFoundation (`AVCaptureSession`) |
| RAW format | DNG (`RAW_SENSOR`) | ProRAW (`rawFormat`) |
| Exposure control | `CONTROL_AE_EXPOSURE_COMPENSATION` | `exposureTargetBias` |
| Bridge | JNI (`mobile-ffi/src/android/camera.rs`) | C ABI (`mobile-ffi/src/ios/camera.rs`) |
| Config types | `mobile-core/src/pipeline/capture/bracket_config.rs` | Same (shared) |
| UI | `mobile-ui/src/ui/shared/capture/bracket_view.rs` | Same (shared) |
| Auto-suggest (NEW) | `mobile-ai/src/models/capture/auto_bracket.rs` | Same (shared) |
