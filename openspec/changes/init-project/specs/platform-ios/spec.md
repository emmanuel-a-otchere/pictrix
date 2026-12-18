# Delta for iOS Platform Specification

## ADDED Requirements


## Purpose

Defines the iOS-specific platform layer — camera bridge (AVFoundation),
storage (FileProvider/Photos), sensors (CoreMotion), C ABI interface, and
Xcode packaging. All iOS-specific code is isolated in dedicated trees.



### Requirement: AVFoundation Camera Bridge
The iOS platform SHALL provide a camera bridge using AVFoundation
for RAW capture, exposure bracketing, and manual focus control.

#### Scenario: ProRAW capture
- GIVEN a camera device with ProRAW capability
- WHEN a RAW capture is requested
- THEN `rawFormat` is used in the photo settings
- AND the result is a DNG file

#### Scenario: Exposure bracket
- GIVEN a bracket capture is requested
- WHEN frames are captured
- THEN `exposureTargetBias` is set per frame
- AND exposure is locked between frames

#### Scenario: Manual focus
- GIVEN a focus bracket is requested
- WHEN frames are captured
- THEN `focusMode` is set to `.locked`
- AND `lensPosition` is set per frame (normalized 0.0-1.0)

### Requirement: Photo Library Storage
The iOS platform SHALL use the Photos framework for photo library
access and export publishing.

#### Scenario: Importing a photo
- GIVEN a photo in the device photo library
- WHEN the library is scanned
- THEN photos are listed via `PHAsset` queries
- AND photos are accessed via `PHImageManager`

#### Scenario: Exporting a photo
- GIVEN a processed image ready for export
- WHEN the user saves to Photos
- THEN the image is published via `PHPhotoLibrary`
- AND the image appears in the device photo library

### Requirement: FileProvider Storage
The iOS platform SHALL support the FileProvider framework for
user-selected folder access and document management.

#### Scenario: Document picker
- GIVEN the user wants to import from Files
- WHEN the document picker is shown
- THEN `UIDocumentPickerViewController` is presented
- AND selected files are copied to app sandbox

### Requirement: CoreMotion Bridge
The iOS platform SHALL provide access to gyroscope and accelerometer
data via CoreMotion for panorama guidance and stability detection.

#### Scenario: Device motion data
- GIVEN panorama capture is active
- WHEN motion data is needed
- THEN `CMDeviceMotion` updates are streamed
- AND rotation rate and gravity are extracted
- AND data is passed to the Rust core via C ABI

### Requirement: C ABI Bridge
The iOS platform SHALL communicate with the Rust core via a C ABI
(extern "C" functions). The bridge SHALL be defined in `mobile-ffi/src/ios/`.

#### Scenario: Swift-to-Rust call
- GIVEN a Swift method needs Rust processing
- WHEN the C ABI bridge is invoked
- THEN the call marshals arguments to C-compatible types
- AND the Rust function executes
- AND the result is returned to Swift

#### Scenario: Rust-to-Swift callback
- GIVEN a Rust worker needs to notify the UI
- WHEN a callback is triggered
- THEN the C ABI bridge calls a Swift closure
- AND the call is dispatched on the main thread
- AND the UI is updated

### Requirement: Background Task Handling
The iOS platform SHALL handle background task constraints appropriately.
Long-running tasks SHALL complete before the app is suspended or
use background task APIs where available.

#### Scenario: Background export
- GIVEN an export is started
- WHEN the app is backgrounded
- THEN the export continues using `BGTaskScheduler` (if registered)
- OR the user is notified to keep the app open
- AND progress is preserved for resume

### Requirement: Safe Area Handling
The iOS platform SHALL respect safe area insets for all UI layouts,
accounting for notches, Dynamic Island, and home indicator.

#### Scenario: Safe area layout
- GIVEN a device with a notch
- WHEN the app is displayed
- THEN content respects safe area insets
- AND critical UI elements are below the notch
- AND the home indicator area is respected

### Requirement: Swipe-Back Navigation
The iOS platform SHALL support the standard iOS swipe-from-edge
back gesture for navigation.

#### Scenario: Swipe back during editing
- GIVEN the user is in the develop view
- WHEN the user swipes from the left edge
- THEN the view dismisses (with unsaved changes confirmation)
- AND the user returns to the library

### Requirement: Xcode Packaging
The iOS app SHALL be packaged as an IPA using Xcode, incorporating
Rust static libraries built for iOS targets.

#### Scenario: Debug build
- GIVEN the project is cloned
- WHEN the Rust build script runs (`ios/scripts/build_rust.sh`)
- THEN Rust static libraries are compiled for iOS targets
- AND a universal framework is created (device + simulator)
- AND the Xcode project builds and runs on a device/simulator

## Stack

| Component | Technology |
|---|---|
| Language | Swift |
| Camera | AVFoundation (`AVCaptureSession`) |
| Storage | Photos framework, FileProvider |
| Sensors | CoreMotion (`CMDeviceMotion`) |
| Bridge | C ABI (`extern "C"`) |
| UI rendering | egui/eframe with Metal backend via wgpu |
| Build | Xcode, cargo-lipo, custom build scripts |
| Min iOS | 16.0 |
| Target | iPhone, iPad |
| Native deps | LibRaw, Lensfun, ONNX Runtime (via build scripts) |

## Directory Structure

```
ios/
├── Pictrix.xcodeproj/
│   └── project.pbxproj
├── Pictrix/
│   ├── AppDelegate.swift
│   ├── SceneDelegate.swift
│   ├── CameraController.swift       # AVFoundation bridge
│   ├── MotionManager.swift          # CoreMotion bridge
│   ├── StorageManager.swift         # Photos + FileProvider
│   ├── ExportPublisher.swift        # Photos publishing
│   ├── CalibRawBridge.swift         # C ABI interface
│   └── ...
├── Pictrix.entitlements
├── Info.plist
└── scripts/
    ├── build_rust.sh                # cargo build for iOS targets
    ├── build_libraw.sh
    └── build_lensfun.sh

mobile-ffi/src/ios/
├── mod.rs
├── callbacks.rs
├── camera.rs              # AVFoundation bridge
├── sensors.rs             # CoreMotion bridge
├── export.rs
├── library.rs
├── sidecars.rs
└── ...

mobile-ui/src/ios/
├── mod.rs
├── safe_area.rs
├── swipe_back.rs
└── ...

design-tokens-ios/
└── src/lib.rs             # iOS token overrides

design-components-ios/
└── src/
    ├── safe_area.rs
    ├── swipe_back.rs
    ├── haptic_feedback.rs
    └── ...
```
