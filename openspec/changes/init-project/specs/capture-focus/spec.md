# Delta for Focus Bracket Capture Specification

## ADDED Requirements


## Purpose

Defines the focus bracket capture capability — automatically capturing
a sequence of frames at different focus distances for focus stacking,
with focus peaking assistance for manual focus brackets.



### Requirement: Automatic Focus Bracket
The system SHALL capture a sequence of frames at progressively different
focus distances using the platform camera API's manual focus control.

#### Scenario: Auto focus bracket on Android
- GIVEN the user configures a 5-frame focus bracket
- WHEN the shutter is pressed on Android
- THEN Camera2 API captures 5 frames with varying `LENS_FOCUS_DISTANCE`
- AND each frame is saved as RAW
- AND focus distances are tagged in metadata

#### Scenario: Auto focus bracket on iOS
- GIVEN the user configures a 5-frame focus bracket
- WHEN the shutter is pressed on iOS
- THEN AVFoundation captures 5 frames with varying `lensPosition`
- AND each frame is saved as RAW
- AND focus distances are tagged in metadata

### Requirement: Focus Range Configuration
The system SHALL allow the user to configure the near and far focus
distances for the bracket, along with the number of frames.

#### Scenario: Macro focus bracket
- GIVEN the user is photographing a small subject
- WHEN the user sets near=5cm and far=20cm with 7 frames
- THEN 7 frames are captured between 5cm and 20cm
- AND focus step size is automatically calculated

#### Scenario: Landscape focus bracket
- GIVEN the user is photographing a landscape
- WHEN the user sets near=2m and far=infinity with 5 frames
- THEN 5 frames are captured from 2m to infinity
- AND the hyperfocal distance is suggested

### Requirement: Focus Peaking
The system SHALL provide a focus peaking overlay during manual focus
adjustment, highlighting in-focus edges in real-time.

#### Scenario: Manual focus with peaking
- GIVEN the user is manually adjusting focus
- WHEN focus peaking is enabled
- THEN in-focus edges are highlighted with a colored overlay
- AND the overlay intensity is adjustable
- AND the overlay color follows the design token `capture.focusPeaking`

### Requirement: Focus Distance Display
The system SHALL display the current focus distance during capture,
in meters or diopters depending on user preference.

#### Scenario: Focus distance display
- GIVEN the camera is focused at 0.5 meters
- WHEN the focus distance display is visible
- THEN "0.5m" is shown
- AND a focus scale bar shows near/far range

### Requirement: Bracket Preview
The system SHALL show a filmstrip of captured focus bracket frames
with their focus distance labels.

#### Scenario: During focus bracket capture
- GIVEN a 5-frame focus bracket is in progress
- WHEN 3 frames have been captured
- THEN the filmstrip shows 3 thumbnails with focus distance labels
- AND 2 remaining slots are shown as pending

### Requirement: Auto Focus Bracket Suggestion (NEW)
The system MAY analyze the scene to suggest optimal focus bracket
parameters (near/far distances, frame count).

#### Scenario: Auto-suggested bracket
- GIVEN a scene with foreground and background subjects
- WHEN auto-suggestion runs
- THEN near/far distances are suggested based on subject depths
- AND frame count is suggested based on depth range

## Stack

| Component | Android | iOS |
|---|---|---|
| Camera API | Camera2 | AVFoundation |
| Focus control | `LENS_FOCUS_DISTANCE` (diopters) | `lensPosition` (normalized) |
| Focus mode | `CONTROL_AF_MODE_OFF` (manual) | `focusMode = .locked` |
| Focus peaking | `mobile-gpu/src/pipeline/capture/focus_peaking.rs` | Same (shared) |
| Peaking shader | `mobile-gpu/src/shaders/stack/focus_peaking.wgsl` | Same (shared) |
| Config types | `mobile-core/src/pipeline/capture/focus_config.rs` | Same (shared) |
| Bridge | JNI (`mobile-ffi/src/android/camera.rs`) | C ABI (`mobile-ffi/src/ios/camera.rs`) |
| UI | `mobile-ui/src/ui/shared/capture/focus_view.rs` | Same (shared) |
