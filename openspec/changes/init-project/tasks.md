# Tasks: Initial Project Setup

## Current implementation status

- Focus stacking now has CPU Laplacian-pyramid fusion, cube-root encoding, salience selection, translation registration, ringing suppression, and relative depth/confidence metadata with synthetic tests. Homography focus-breathing correction, automatic bracket grouping, GPU acceleration, and focus peaking remain open.
- Panorama now has a CPU rectilinear/perspective baseline with multiscale Harris features, orientation descriptors, ratio/mutual matching, RANSAC homography verification, match-based exposure gains, multi-band blending, and largest-covered-rectangle cropping. SIFT, KD-tree matching, camera solving, cylindrical/spherical projection, max-flow seams, tiled/GPU compositing, guided capture, and live preview remain open.
- Merge jobs use operation-specific defaults and real decoded library images. Missing capture metadata and decode failures are reported instead of replaced with synthetic frames. Checkboxes below remain unchecked when any part of a task is outstanding.
- Merge masters now use linear Rec.2020 TIFF with an embedded ICC profile: float32 for HDR, focus, burst, night, and RAW/scene-raster panorama, and 16-bit for rendered panorama. TIFF decoding preserves HDR values and converts Rec.2020 back to the shared linear-sRGB working space so Develop reopens the saved master.

## 1. Repository & Workspace Setup

- [ ] 1.1 Create Pictrix repository structure with Cargo workspace and verify `cargo build` succeeds on the empty workspace
- [ ] 1.2 Fork required CalibRaw crates (core, gpu, ai) into the new workspace and verify they compile
- [ ] 1.3 Set up `xtask` crate with `arch-check` command and verify boundary enforcement works
- [ ] 1.4 Configure CI pipeline (GitHub Actions) for Rust checks and verify it passes

## 2. Design Token System

- [ ] 2.1 Create `design-tokens` crate with primitive token JSON files and verify code generation produces valid Rust constants
- [ ] 2.2 Create semantic token JSON files with light/dark mappings and verify resolution logic
- [ ] 2.3 Create `design-tokens-android` crate with Android overrides and verify metric values (40dp control height, 48dp touch target)
- [ ] 2.4 Create `design-tokens-ios` crate with iOS overrides and verify metric values (44pt control height, 44pt touch target)
- [ ] 2.5 Implement `TokenProvider` trait and resolution logic and verify token resolution returns correct values for each platform
- [ ] 2.6 Create theme definitions (Obsidian Blue, Plain Grey, Porcelain, etc.) and verify theme switching updates all tokens

## 3. Design Component Library

- [ ] 3.1 Create `design-components` crate with basic components (buttons, inputs, layout) and verify components render with correct tokens
- [ ] 3.2 Create photo domain components (histogram, tone curve, color wheel) and verify they render correctly with test data
- [ ] 3.3 Create `design-components-android` with ripple effect and back handler and verify on Android emulator
- [ ] 3.4 Create `design-components-ios` with safe area and swipe-back and verify on iOS simulator

## 4. Engine Core Crate

- [ ] 4.1 Set up `mobile-core` crate with module structure mirroring CalibRaw and verify it compiles independently
- [x] 4.2 Integrate LibRaw and Rawler for RAW decoding and verify a test RAW file loads correctly
- [x] 4.3 Integrate Lensfun for lens correction and verify a test lens profile is found
- [x] 4.4 Port color math modules (color_math, matrix, sigmoid, basicadj) and verify color transformations produce expected output
- [ ] 4.5 Port sidecar system with migration support and verify sidecars save/load correctly
- [ ] 4.6 Port alignment module (homography registration) and verify alignment of test image pairs

## 5. Engine GPU Crate

- [ ] 5.1 Set up `mobile-gpu` crate with headless wgpu device creation and verify device initializes on both platforms
- [ ] 5.2 Port core WGSL shaders (common, tonemap, basic_adjustments) and verify they compile via naga
- [ ] 5.3 Implement memory budget management and verify budgets are enforced on constrained devices
- [ ] 5.4 Port the main rendering pipeline (gpu.rs) and verify a test image renders correctly
- [ ] 5.5 Implement tiled export and verify large images export without OOM
- [ ] 5.6 Set up persistent program cache and verify programs are cached across launches

## 6. Engine AI Crate

- [ ] 6.1 Set up `mobile-ai` crate with ONNX Runtime integration and verify a test model loads
- [ ] 6.2 Implement model registry with download and SHA-256 verification and verify model download flow
- [ ] 6.3 Implement AI job scheduling with slot mechanism and verify concurrent jobs are serialized
- [ ] 6.4 Port Greycard denoise model integration and verify denoise produces expected output
- [ ] 6.5 Implement device capability detection and verify quality tier selection is appropriate

## 7. Stacking Modules — HDR

- [ ] 7.1 Port `hdr.rs` (HdrAccumulator) from CalibRaw and verify merge of test bracket produces correct output
- [ ] 7.2 Port GPU HDR merge entry point and verify GPU-accelerated merge matches CPU output
- [ ] 7.3 Implement bracket detection module and verify it correctly groups test photo sets
- [ ] 7.4 Implement deghosting and verify moving subjects are suppressed in test brackets
- [ ] 7.5 Create HDR WGSL shaders (hdr_merge, hdr_deghost) and verify GPU output matches CPU reference

## 8. Stacking Modules — Focus Stack

- [ ] 8.1 Port `focus_stack.rs` (FocusStack) from CalibRaw and verify merge of test focus bracket
- [x] 8.2 Port `pyramid.rs` (Laplacian pyramid) and verify decomposition/reconstruction
- [ ] 8.3 Port GPU focus stack entry point and verify GPU output matches CPU
- [ ] 8.4 Implement saliency map module and verify saliency computation on test images
- [ ] 8.5 Implement depth-from-focus module and verify depth map generation from test stack
- [ ] 8.6 Create focus stacking WGSL shaders (focus_saliency, focus_blend) and verify GPU output

## 9. Stacking Modules — Panorama

- [ ] 9.1 Port panorama modules (features, matching, camera, projection, seams, blend, etc.) and verify stitching of test frame sets
- [ ] 9.2 Port GPU panorama compositing and verify tiled compositing of large panoramas
- [ ] 9.3 Implement guided capture modules (pano_guide, level_guide) and verify overlap detection
- [ ] 9.4 Create panorama WGSL shaders (pano_warp, pano_blend) and verify GPU warping/blending
- [ ] 9.5 Implement live panorama preview and verify real-time preview during capture

## 10. Stacking Modules — Burst & Night (NEW)

- [ ] 10.1 Implement super-resolution module (registration, reconstruction) and verify 2x upscaling of test bursts
- [ ] 10.2 Implement night mode stacking module and verify noise reduction on test night frames
- [ ] 10.3 Create burst/night WGSL shaders (super_res, night_stack) and verify GPU output
- [ ] 10.4 Implement stability guidance module and verify stability scoring

## 11. App Coordination Crate

- [ ] 11.1 Set up `mobile-app` crate with state structs and verify no egui dependency
- [ ] 11.2 Define `Platform` trait with all required methods and verify trait object safety
- [ ] 11.3 Implement `MergeService` with HDR/focus/panorama orchestration and verify merge flow end-to-end
- [ ] 11.4 Implement `CaptureService` with bracket/pano/focus orchestration and verify capture flow
- [ ] 11.5 Implement job scheduling with cancellation and verify jobs can be cancelled cleanly
- [ ] 11.6 Implement sidecar persistence scheduling and verify debounced saves

## 12. Android Platform

- [ ] 12.1 Create `android/` Gradle project with basic activity and verify app launches on emulator
- [ ] 12.2 Implement Camera2 bridge (RAW capture, exposure bracket, manual focus) and verify capture on test device
- [ ] 12.3 Implement SensorManager bridge (gyroscope, accelerometer) and verify sensor data streaming
- [ ] 12.4 Implement MediaStore/SAF storage bridge and verify import/export
- [ ] 12.5 Implement JNI bridge in `mobile-ffi/src/android/` and verify Java↔Rust communication
- [ ] 12.6 Set up CMake build for LibRaw, Lensfun, ONNX Runtime and verify native dependencies link
- [ ] 12.7 Implement foreground service for background tasks and verify export continues when backgrounded

## 13. iOS Platform

- [ ] 13.1 Create `ios/` Xcode project with basic app and verify app launches on simulator
- [ ] 13.2 Implement AVFoundation bridge (ProRAW capture, exposure bracket, manual focus) and verify capture on test device
- [ ] 13.3 Implement CoreMotion bridge (gyroscope, accelerometer) and verify motion data streaming
- [ ] 13.4 Implement Photos/FileProvider storage bridge and verify import/export
- [ ] 13.5 Implement C ABI bridge in `mobile-ffi/src/ios/` and verify Swift↔Rust communication
- [ ] 13.6 Create Rust build scripts (build_rust.sh, build_libraw.sh, build_lensfun.sh) and verify static libraries build
- [ ] 13.7 Implement safe area handling and verify layout on notched devices

## 14. Capture UI

- [ ] 14.1 Create capture home view with mode picker and verify navigation between capture modes
- [ ] 14.2 Create bracket capture view with live preview and filmstrip and verify bracket capture flow on both platforms
- [ ] 14.3 Create panorama capture view with overlap guidance and verify guided capture on both platforms
- [ ] 14.4 Create focus capture view with focus peaking and verify focus bracket flow on both platforms
- [ ] 14.5 Create shared capture components (shutter button, mode selector, stability indicator) and verify rendering

## 15. Stacking UI

- [ ] 15.1 Create merge picker view with bracket/focus group detection and verify frame selection
- [ ] 15.2 Create merge dialog with per-kind options and verify option persistence
- [ ] 15.3 Create merge progress view with real-time updates and verify progress reporting
- [ ] 15.4 Create ghost review view for HDR and verify ghost mask editing
- [ ] 15.5 Create seam review view for panorama and verify seam adjustment

## 16. Integration & Verification

- [ ] 16.1 Run `cargo xtask arch-check` and verify all crate boundaries are enforced
- [ ] 16.2 Run full test suite (`cargo test --workspace`) and verify all tests pass
- [ ] 16.3 Perform end-to-end HDR bracket capture → merge → edit → export on Android and verify output quality
- [ ] 16.4 Perform end-to-end HDR bracket capture → merge → edit → export on iOS and verify output quality
- [ ] 16.5 Perform end-to-end panorama capture → stitch → edit → export on both platforms and verify output quality
- [ ] 16.6 Perform end-to-end focus bracket capture → stack → edit → export on both platforms and verify output quality
- [ ] 16.7 Verify design token consistency across platforms (same semantic tokens resolve to platform-appropriate values)
- [ ] 16.8 Validate all OpenSpec specs with `openspec validate --all` and verify no errors

## Workflow follow-up

- Archive this change after all tasks are complete and reviewed.
- Verify the archived specs accurately describe the implemented system.
- Create follow-up changes for any gaps discovered during implementation.
