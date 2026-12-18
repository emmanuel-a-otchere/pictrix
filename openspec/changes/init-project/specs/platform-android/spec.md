# Delta for Android Platform Specification

## ADDED Requirements


## Purpose

Defines the Android-specific platform layer — camera bridge (Camera2 API),
storage (MediaStore/SAF), sensors (SensorManager), JNI interface, and
Gradle packaging. All Android-specific code is isolated in dedicated trees.



### Requirement: Camera2 API Bridge
The Android platform SHALL provide a camera bridge using the Camera2 API
for RAW capture, exposure bracketing, and manual focus control.

#### Scenario: RAW capture
- GIVEN a camera device with RAW capability
- WHEN a RAW capture is requested
- THEN `RAW_SENSOR` format is used
- AND the result is a DNG file

#### Scenario: Exposure bracket
- GIVEN a bracket capture is requested
- WHEN frames are captured
- THEN `CONTROL_AE_EXPOSURE_COMPENSATION` is set per frame
- AND `CONTROL_AE_MODE` is set to `ON` for auto-exposure base

#### Scenario: Manual focus
- GIVEN a focus bracket is requested
- WHEN frames are captured
- THEN `CONTROL_AF_MODE` is set to `OFF`
- AND `LENS_FOCUS_DISTANCE` is set per frame (in diopters)

### Requirement: MediaStore Storage
The Android platform SHALL use MediaStore for photo library access
and export publishing on Android 10+ (API 29+).

#### Scenario: Importing a photo
- GIVEN a photo in the device gallery
- WHEN the library is scanned
- THEN photos are listed via MediaStore queries
- AND content URIs are used for access

#### Scenario: Exporting a photo
- GIVEN a processed image ready for export
- WHEN the user saves to gallery
- THEN the image is published via MediaStore
- AND the image appears in the device gallery

### Requirement: Storage Access Framework
The Android platform SHALL support the Storage Access Framework (SAF)
for user-selected folder access on all Android versions.

#### Scenario: Folder access
- GIVEN the user grants folder access via SAF
- WHEN photos in that folder are accessed
- THEN content URIs from the tree are used
- AND sidecar files are read/written through the same tree

### Requirement: Sensor Manager Bridge
The Android platform SHALL provide access to gyroscope and accelerometer
data via SensorManager for panorama guidance and stability detection.

#### Scenario: Gyroscope data
- GIVEN panorama capture is active
- WHEN gyroscope data is needed
- THEN `SensorManager.TYPE_GYROSCOPE` events are streamed
- AND rotation vectors are computed
- AND data is passed to the Rust core via JNI

### Requirement: JNI Bridge
The Android platform SHALL communicate with the Rust core via JNI
(Java Native Interface). The bridge SHALL be defined in `mobile-ffi/src/android/`.

#### Scenario: Java-to-Rust call
- GIVEN a Java method needs Rust processing
- WHEN the JNI bridge is invoked
- THEN the call marshals arguments to Rust
- AND the Rust function executes
- AND the result is returned to Java

#### Scenario: Rust-to-Java callback
- GIVEN a Rust worker needs to notify the UI
- WHEN a callback is triggered
- THEN the JNI bridge calls a Java method
- AND the call is dispatched on the correct thread
- AND the UI is updated

### Requirement: Foreground Service for Long Tasks
The Android platform SHALL use a foreground service with notification
for long-running tasks (export, merge) that must continue when the
app is backgrounded.

#### Scenario: Background export
- GIVEN an export is started
- WHEN the app is backgrounded
- THEN a foreground service keeps the export running
- AND a notification shows progress
- AND the export completes successfully

### Requirement: Edge-to-Edge Display
The Android platform SHALL support edge-to-edge display with proper
handling of system bars (status bar, navigation bar).

#### Scenario: Edge-to-edge layout
- GIVEN a device with gesture navigation
- WHEN the app is displayed
- THEN content extends behind system bars
- AND critical UI elements are inset from system bars
- AND the status bar style matches the theme

### Requirement: Back Button Handling
The Android platform SHALL handle the system back button appropriately
for navigation within the app.

#### Scenario: Back during capture
- GIVEN a capture session is active
- WHEN the back button is pressed
- THEN the capture is cancelled (with confirmation if frames exist)
- AND the user returns to the previous screen

### Requirement: Gradle Packaging
The Android app SHALL be packaged as an APK/AAB using Gradle with
the Android Gradle Plugin, incorporating Rust native libraries via
cargo-ndk.

#### Scenario: Debug build
- GIVEN the project is cloned
- WHEN `./gradlew assembleDebug` is run
- THEN Rust libraries are compiled for Android targets
- AND the APK is produced with embedded native libs
- AND the app is installable on a device

## Stack

| Component | Technology |
|---|---|
| Language | Kotlin / Java |
| Camera | Camera2 API (`android.hardware.camera2`) |
| Storage | MediaStore, Storage Access Framework |
| Sensors | SensorManager (gyroscope, accelerometer) |
| Bridge | JNI (`jni` crate 0.22) |
| Native activity | `android-activity` crate 0.6 |
| Build | Gradle, AGP, cargo-ndk 4.1.2, CMake |
| NDK | Android NDK 28.2 |
| Min SDK | 26 (Android 8.0) |
| Target SDK | 36 |
| Native deps | LibRaw, Lensfun, ONNX Runtime (via CMake) |

## Directory Structure

```
android/
├── app/
│   ├── build.gradle
│   └── src/main/
│       ├── AndroidManifest.xml
│       ├── java/de/pictrix/mobile/
│       │   ├── CalibRawActivity.java
│       │   ├── CameraController.java      # Camera2 bridge
│       │   ├── SensorHelper.java          # SensorManager bridge
│       │   ├── StorageManager.java        # MediaStore + SAF
│       │   ├── ExportPublisher.java       # MediaStore publishing
│       │   └── ...
│       ├── cpp/
│       │   └── CMakeLists.txt             # LibRaw, Lensfun, ONNX
│       └── res/
└── build.gradle

mobile-ffi/src/android/
├── mod.rs
├── callbacks.rs
├── camera.rs              # Camera2 bridge
├── sensors.rs             # SensorManager bridge
├── export.rs
├── library.rs
├── sidecars.rs
└── ...

mobile-ui/src/android/
├── mod.rs
├── back_handler.rs
├── edge_to_edge.rs
└── ...

design-tokens-android/
└── src/lib.rs             # Android token overrides

design-components-android/
└── src/
    ├── back_handler.rs
    ├── ripple_effect.rs
    └── ...
```
