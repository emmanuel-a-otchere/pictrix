# Design: Initial Project Setup

## Technical Approach

Pictrix forks the existing CalibRaw Rust workspace and restructures it
for mobile-first computational photography. The architecture maximizes code
sharing (~90%) between iOS and Android while isolating platform-specific code
in dedicated trees. A three-tier design token system ensures visual consistency
with platform-appropriate adaptations.

## Stack

| Layer | Technology | Reason |
|---|---|---|
| Engine core | Rust 1.95+ | Memory safety, performance, existing CalibRaw investment |
| GPU compute | wgpu 30 + WGSL | Cross-platform Vulkan (Android) / Metal (iOS) abstraction |
| UI framework | egui/eframe 0.36 | Immediate-mode UI, same code renders on both platforms |
| Design tokens | JSON → Rust codegen | Centrally controlled, type-safe, build-time generated |
| AI inference | ONNX Runtime via `ort` 2.0 | Cross-platform model runtime, GPU/CPU providers |
| RAW decoding | LibRaw + Rawler | Broadest camera support, existing CalibRaw integration |
| Android shell | Kotlin/Java + JNI | Native camera/storage/sensor APIs |
| iOS shell | Swift + C ABI | Native camera/storage/sensor APIs |
| Build (Android) | Gradle + cargo-ndk + CMake | Standard Android build, native dependency management |
| Build (iOS) | Xcode + cargo-lipo | Standard iOS build, universal framework creation |
| App coordination | Rust (no egui) | Presentation-independent services and state |

## Architecture Decisions

### Decision: Rust Workspace with Crate Boundaries

The engine is organized as a Cargo workspace with strict crate boundaries
enforced by `cargo xtask arch-check`. This follows the existing CalibRaw
pattern and ensures clean separation of concerns.

**Alternatives considered:**
- **Single monolithic crate**: Rejected — no enforced boundaries, harder to
  maintain, slower compilation.
- **Polyrepo (separate repos per crate)**: Rejected — too much overhead for
  a project of this size, harder to keep versions in sync.

### Decision: Three-Tier Design Token System

Design tokens are organized in three tiers: primitive (raw values), semantic
(purpose-driven mappings), and platform (per-OS overrides). Tokens are defined
in JSON and code-generated to Rust constants.

**Alternatives considered:**
- **Rust constants only**: Rejected — not designer-friendly, no central
  source of truth for non-engineers.
- **CSS-like custom properties at runtime**: Rejected — adds runtime overhead,
  no compile-time type safety.
- **Using Moduwu as-is**: Rejected — Moduwu is egui-specific and doesn't
  support the platform inheritance model needed for iOS/Android differentiation.

### Decision: Platform Trait Abstraction

A `dyn Platform` trait abstracts all OS-specific services (camera, storage,
sensors, notifications). Each platform provides its own implementation.
This is the primary mechanism for code sharing.

**Alternatives considered:**
- **Conditional compilation (`#[cfg(target_os)]`)**: Rejected — scatters
  platform logic throughout the codebase, harder to test.
- **Separate app binaries per platform**: Rejected — duplicates too much
  logic, defeats the purpose of code sharing.

### Decision: egui for UI (Not Native UI)

The UI is built with egui/eframe rather than native SwiftUI/Jetpack Compose.
This maximizes code sharing — the same UI code runs on both platforms.

**Alternatives considered:**
- **Native UI (SwiftUI + Compose)**: Rejected — doubles UI development effort,
  no code sharing, inconsistent behavior between platforms.
- **Flutter/React Native**: Rejected — no access to WGSL/Metal/Vulkan compute
  shaders, would need native bridges anyway for the GPU pipeline.
- **Kotlin Multiplatform**: Rejected — same GPU compute limitation, immature
  iOS support for our use case.

### Decision: wgpu for GPU Compute

wgpu abstracts over Vulkan (Android) and Metal (iOS), allowing the same WGSL
shaders to run on both platforms.

**Alternatives considered:**
- **Native Vulkan + Metal**: Rejected — requires maintaining two separate
  shader codebases (SPIR-V + MSL).
- **OpenGL ES**: Rejected — no compute shader support on iOS, weaker
  performance than Vulkan/Metal.
- **CUDA/Metal direct**: Rejected — CUDA is NVIDIA-only, Metal is iOS-only.

## Data Flow

### Capture Flow (HDR Bracket Example)

```
User taps "HDR" in CaptureView (mobile-ui/shared)
       │
       ▼
CaptureService::start_bracket_capture() (mobile-app)
       │
       ▼
Platform::capture_bracket(config) (dyn Platform)
       │
       ├── Android: CameraController.java → Camera2 API
       └── iOS: CameraController.swift → AVFoundation
       │
       ▼
N RAW frames captured → staging directory
       │
       ▼
MergeService::start_hdr_merge() (mobile-app)
       │
       ▼
mobile_gpu::merge_hdr_bracket() (mobile-gpu)
       │
       ├── SourceDeveloper: decode + develop each RAW
       ├── AlignmentReference: register frames
       ├── HdrAccumulator: weighted merge (mobile-core)
       └── MergedImage: float32 TIFF master
       │
       ▼
Platform::export_document() → saved to library
       │
       ▼
Opened in Develop view for further editing
```

### Design Token Resolution Flow

```
Component requests SemanticToken::SurfacePanel
       │
       ▼
TokenProvider::resolve(token, theme, mode)
       │
       ├── Check platform overrides (design-tokens-android/ios)
       │   └── If override exists → return override value
       │
       ├── Look up semantic mapping (design-tokens/semantic.json)
       │   └── surface.panel → {color.grey.900} (dark mode)
       │
       └── Resolve primitive value (design-tokens/primitive.json)
           └── {color.grey.900} → #111827
           │
           ▼
       Return Color32::from_rgb(17, 24, 39)
```

## Crate/Module Changes

### New Crates

| Crate | Purpose |
|---|---|
| `design-tokens` | Primitive + semantic token definitions, code generation |
| `design-tokens-android` | Android platform token overrides |
| `design-tokens-ios` | iOS platform token overrides |
| `design-components` | Shared UI component library |
| `design-components-android` | Android-specific components |
| `design-components-ios` | iOS-specific components |
| `mobile-core` | Image models, color math, RAW loading, pipeline modules |
| `mobile-gpu` | wgpu pipelines, WGSL shaders, tiled renderer |
| `mobile-ai` | ONNX Runtime, AI models, job scheduling |
| `mobile-app` | App state, services, platform trait (NO egui) |
| `mobile-ffi` | C ABI bridges (android/ + ios/ trees) |
| `mobile-ui` | egui-based UI layer |

### New Modules (Stacking)

| Module | Crate | Purpose |
|---|---|---|
| `pipeline/stack/` | `mobile-core` | Unified stacking framework, bracket detection, ghost detection, saliency, depth-from-focus, super-res, night mode |
| `pipeline/capture/` | `mobile-core` | Capture configuration types |
| `pipeline/guided/` | `mobile-core` | Guided capture assistance (pano, level, stability) |
| `pipeline/stack/` | `mobile-gpu` | GPU-accelerated stacking operations |
| `pipeline/capture/` | `mobile-gpu` | GPU capture aids (live HDR, live pano, focus peaking) |
| `shaders/stack/` | `mobile-gpu` | Stacking WGSL shaders (11 new) |
| `shaders/capture/` | `mobile-gpu` | Capture WGSL shaders (3 new) |
| `models/stack/` | `mobile-ai` | AI-assisted stacking (ghost detect, align refine, quality) |
| `models/capture/` | `mobile-ai` | AI-assisted capture (scene detect, auto bracket, stability) |

### New Modules (App & UI)

| Module | Crate | Purpose |
|---|---|---|
| `app/merge_state.rs` | `mobile-app` | Merge job coordination |
| `app/capture_state.rs` | `mobile-app` | Capture session state |
| `services/merge_service.rs` | `mobile-app` | Merge orchestration |
| `services/capture_service.rs` | `mobile-app` | Capture orchestration |
| `ui/shared/capture/` | `mobile-ui` | Capture views (13 files) |
| `ui/shared/stacking/` | `mobile-ui` | Stacking views (9 files) |

## Platform Impact

| Platform | Impact |
|---|---|
| Android | New `android/` Gradle project, Camera2 bridge, SensorManager bridge, MediaStore/SAF storage, JNI interface in `mobile-ffi/src/android/` |
| iOS | New `ios/` Xcode project, AVFoundation bridge, CoreMotion bridge, Photos/FileProvider storage, C ABI interface in `mobile-ffi/src/ios/` |
| Shared | All engine crates, design token crates, shared UI components, app coordination layer |

## Alternatives Considered

### Alternative: Build on CalibRaw Directly (No Fork)

Extend the existing CalibRaw repository with mobile-specific features.
Rejected because: CalibRaw's desktop-first architecture would accumulate
mobile-specific complexity, and the GPL license implications of mixing
mobile app store distribution with the existing codebase need careful
separation.

### Alternative: Native UI with Shared Rust Core

Use SwiftUI for iOS and Jetpack Compose for Android, with a shared Rust
core for processing. Rejected because: doubles UI development effort,
creates inconsistent UX between platforms, and the computational photography
focus means the UI is relatively simple compared to the processing pipeline.

### Alternative: Cloud-Based Processing

Offload stacking/stitching to a cloud service. Rejected because: CalibRaw's
core principle is on-device processing for privacy, cloud processing adds
latency and recurring costs, and mobile network conditions make cloud
processing unreliable.

## Open Questions

- [ ] App store distribution: Will the GPL-3.0 license of CalibRaw components
  be compatible with Apple App Store / Google Play distribution? May need
  to re-license or separate GPL components. — Deferred to legal review.
- [ ] ProRAW on iOS: ProRAW is only available on iPhone 12 Pro and later.
  How should the app handle devices without ProRAW? — Deferred to implementation;
  will fall back to highest-quality HEIF/JPEG.
- [ ] Android RAW support fragmentation: RAW capture via Camera2 varies
  significantly across manufacturers. How much device-specific testing is
  needed? — Deferred to QA planning.
