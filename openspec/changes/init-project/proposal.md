# Proposal: Initial Project Setup

## Why

Pictrix is a new cross-platform (iOS + Android) computational
photography app built on the CalibRaw Rust engine. This change establishes
the foundational specification for the entire project — defining all
capability domains, the design token system, the modular engine architecture,
and the platform abstraction layer. Without this foundation, subsequent
changes have no source of truth to build against.

## What Changes

- Establish 15 spec domains covering design system, engine (core/gpu/ai),
  stacking (HDR/focus/panorama/burst/night), capture (bracket/panorama/focus),
  platform (Android/iOS), and app coordination
- Define the three-tier design token hierarchy (primitive → semantic → platform)
- Define the modular engine crate structure following CalibRaw patterns
- Define the platform abstraction layer (`Platform` trait) for code sharing
- Introduce new stacking capabilities: burst super-resolution and night mode
- Introduce new capture capabilities: guided panorama, focus bracket with peaking

## Capabilities

### New Capabilities

- `design-system`: Three-tier design token hierarchy, component library, theme system
- `engine-core`: Core image models, color math, RAW loading, sidecar format, pipeline modules
- `engine-gpu`: wgpu device management, WGSL shaders, rendering pipeline, memory budgets
- `engine-ai`: ONNX Runtime integration, model registry, AI job scheduling
- `stacking-hdr`: Multi-exposure bracket merging with deghosting
- `stacking-focus`: Multi-focal stacking via Laplacian pyramid fusion
- `stacking-panorama`: Panorama stitching with SIFT, camera solving, seam finding
- `stacking-burst`: Super-resolution from burst capture (NEW capability)
- `stacking-night`: Night mode long-exposure stacking (NEW capability)
- `capture-bracket`: Automatic exposure bracket capture via platform camera APIs
- `capture-panorama`: Guided panorama capture with overlap detection and gyro assistance
- `capture-focus`: Focus bracket capture with focus peaking assistance
- `platform-android`: Camera2 API, MediaStore/SAF, SensorManager, JNI bridge
- `platform-ios`: AVFoundation, Photos/FileProvider, CoreMotion, C ABI bridge
- `app-coordination`: State management, service layer, platform trait abstraction

### Modified Capabilities

None — this is the initial project setup.

## Impact

- **New repository**: Pictrix (forked from Duecki1/CalibRaw)
- **New crates**: 15+ crates in the Cargo workspace
- **New platforms**: iOS (new), Android (existing in CalibRaw, restructured)
- **Build systems**: Gradle (Android), Xcode (iOS), Cargo (Rust workspace)
- **Design system**: New `design-tokens` and `design-components` crate family
- **Dependencies**: wgpu, egui/eframe, ONNX Runtime, LibRaw, Rawler, Lensfun
