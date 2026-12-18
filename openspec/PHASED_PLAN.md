# Phased Delivery Plan — Pictrix

## Overview

This document defines the phased delivery plan for Pictrix, a cross-platform
(iOS + Android) computational photography app built on the CalibRaw Rust engine.
The plan is organized into 10 phases, each with clear deliverables, dependencies,
and success criteria.

**Total estimated timeline**: 12-18 months (depending on team size)
**Team assumption**: 2-4 engineers (Rust, mobile, GPU experience)

---

## Phase Dependency Graph

```
Phase 0: Foundation
    │
    ├──► Phase 1: Design System ──────────┐
    │                                      │
    └──► Phase 2: Engine Core ───┐         │
              │                   │         │
              └──► Phase 3: Engine GPU ──┐ │         │
                        │                 │ │         │
                        └──► Phase 4: Android MVP ◄─┘ │
                                  │                    │
                                  └──► Phase 5: HDR Stacking
                                  │
                                  ├──► Phase 6: Focus + Panorama
                                  │
                                  └──► Phase 7: iOS Platform ──┘
                                          │
                                          └──► Phase 8: Capture Integration
                                                  │
                                                  ├──► Phase 9: New Stacking (Burst/Night)
                                                  │
                                                  └──► Phase 10: AI + Polish + Release
```

---

## Phase 0: Foundation (Weeks 1-4)

### Goal
Set up the project infrastructure, repository, CI, and development environment.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 0.1 | Repository structure | Cargo workspace with crate skeleton |
| 0.2 | CI pipeline | GitHub Actions for Rust checks (fmt, clippy, test) |
| 0.3 | `xtask` crate | Build tooling with `arch-check` command |
| 0.4 | Development docs | Setup guide, coding standards, PR template |
| 0.5 | OpenSpec init | All spec files validated with `openspec validate` |

### Tasks
- [ ] Create Pictrix repository with Cargo workspace
- [ ] Set up GitHub Actions CI (fmt, clippy, test, arch-check)
- [ ] Create `xtask` crate with architecture boundary checking
- [ ] Write DEVELOPMENT.md with setup instructions
- [ ] Validate all OpenSpec specs
- [ ] Set up issue templates and PR template

### Success Criteria
- [ ] `cargo build` succeeds on empty workspace
- [ ] CI passes on every PR
- [ ] `cargo xtask arch-check` is functional
- [ ] `openspec validate --all` passes
- [ ] New developer can set up environment in < 2 hours

### Dependencies
None — this is the first phase.

---

## Phase 1: Design System (Weeks 3-8)

### Goal
Build the three-tier design token system and component library.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 1.1 | `design-tokens` crate | Primitive + semantic tokens, JSON → Rust codegen |
| 1.2 | `design-tokens-android` | Android platform overrides (40dp controls, ripple) |
| 1.3 | `design-tokens-ios` | iOS platform overrides (44pt controls, safe area) |
| 1.4 | `design-components` | Shared component library (buttons, inputs, layout) |
| 1.5 | Theme system | 6 themes with light/dark variants |
| 1.6 | Photo domain components | Histogram, tone curve, color wheel |

### Tasks
- [ ] Create `design-tokens` crate with primitive token JSON
- [ ] Create semantic token JSON with light/dark mappings
- [ ] Implement build-time code generation (JSON → Rust)
- [ ] Create `design-tokens-android` with Material metric overrides
- [ ] Create `design-tokens-ios` with HIG metric overrides
- [ ] Implement `TokenProvider` trait and resolution logic
- [ ] Create 6 theme definitions
- [ ] Build shared component library (buttons, sliders, cards, dialogs)
- [ ] Build photo domain components (histogram, tone curve, color wheel)
- [ ] Write component documentation and usage examples

### Success Criteria
- [ ] Tokens resolve correctly on both platforms
- [ ] Theme switching updates all components in real-time
- [ ] Component library covers 80% of common UI patterns
- [ ] Photo domain components render correctly with test data
- [ ] Design token changes require only JSON edits (no Rust changes)

### Dependencies
- Phase 0 (Foundation)

### Parallel With
- Phase 2 (Engine Core) — different team members can work on both

---

## Phase 2: Engine Core (Weeks 5-12)

### Goal
Port the core engine from CalibRaw — RAW decoding, color math, sidecar format,
and the processing pipeline module system.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 2.1 | `mobile-core` crate | Crate structure mirroring CalibRaw |
| 2.2 | RAW decoding | LibRaw + Rawler integration |
| 2.3 | Color math | Color spaces, WB, tone mapping, grading |
| 2.4 | Sidecar system | `.pictrix` JSON with migration support |
| 2.5 | Alignment module | Homography registration |
| 2.6 | Pipeline modules | basicadj, geometry, masks, noise, etc. |
| 2.7 | Lensfun integration | Lens correction database |

### Tasks
- [ ] Create `mobile-core` crate with module structure
- [ ] Integrate LibRaw (pinned master) for RAW decoding
- [ ] Integrate Rawler as fallback decoder
- [ ] Port color math modules (color_math, matrix, sigmoid)
- [ ] Port basic adjustments (exposure, WB, contrast, saturation)
- [ ] Port sidecar system with migration framework
- [ ] Port alignment module (homography, Lucas-Kanade)
- [ ] Port geometry modules (crop, rotate, perspective)
- [ ] Port mask system (brush, gradient, radial)
- [ ] Integrate Lensfun for lens correction
- [ ] Port noise reduction module
- [ ] Write unit tests for color math correctness
- [ ] Create test fixture dataset (RAW files, sidecars)

### Success Criteria
- [ ] `mobile-core` compiles independently (no GPU/UI deps)
- [ ] Test RAW files from 5+ camera brands decode correctly
- [ ] Color transformations match CalibRaw output (within 1% tolerance)
- [ ] Sidecars save/load correctly with migration from v1.0 format
- [ ] Alignment correctly registers test image pairs
- [ ] `cargo xtask arch-check` passes for `mobile-core`

### Dependencies
- Phase 0 (Foundation)

### Parallel With
- Phase 1 (Design System)

---

## Phase 3: Engine GPU (Weeks 9-16)

### Goal
Port the GPU rendering pipeline — wgpu device, WGSL shaders, memory management,
and tiled export.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 3.1 | `mobile-gpu` crate | wgpu device management |
| 3.2 | Core WGSL shaders | Common, tonemap, basic adjustments |
| 3.3 | Rendering pipeline | Main GPU pipeline (gpu.rs) |
| 3.4 | Memory budget system | Constrained device memory management |
| 3.5 | Tiled export | Large image export without OOM |
| 3.6 | Program cache | Persistent shader compilation cache |

### Tasks
- [ ] Create `mobile-gpu` crate with headless wgpu device
- [ ] Port core WGSL shaders (common, tonemap, view_transform)
- [ ] Port basic adjustment shaders
- [ ] Port the main rendering pipeline
- [ ] Implement memory budget management (RAM/8 working set, RAM/4 admission)
- [ ] Implement tiled export for large images
- [ ] Set up persistent program cache
- [ ] Port demosaicing shaders (Bayer RCD, X-Trans)
- [ ] Port mask rendering shaders
- [ ] Verify shader output matches CPU reference
- [ ] Test on both Vulkan (Android emulator) and Metal (iOS simulator)

### Success Criteria
- [ ] wgpu device initializes on Android (Vulkan) and iOS (Metal)
- [ ] Test image renders correctly through the full pipeline
- [ ] Shader output matches CPU reference (within 1% tolerance)
- [ ] Large images (100MP+) export without OOM on 4GB devices
- [ ] Program cache reduces cold start time by >50%
- [ ] `cargo xtask arch-check` passes for `mobile-gpu`

### Dependencies
- Phase 2 (Engine Core) — needs color math and image models

---

## Phase 4: Android MVP (Weeks 13-20)

### Goal
Get a minimal but functional Android app running end-to-end — import photo,
edit with basic adjustments, export.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 4.1 | Android project | Gradle project with basic activity |
| 4.2 | JNI bridge | Java ↔ Rust communication |
| 4.3 | Storage bridge | MediaStore + SAF import/export |
| 4.4 | Basic UI | Library view, develop view, export |
| 4.5 | `mobile-app` crate | State management, platform trait |
| 4.6 | `mobile-ui` crate | egui-based UI layer |

### Tasks
- [ ] Create `android/` Gradle project
- [ ] Set up CMake for native dependencies (LibRaw, Lensfun)
- [ ] Implement JNI bridge in `mobile-ffi/src/android/`
- [ ] Implement MediaStore import
- [ ] Implement SAF folder access
- [ ] Implement MediaStore export
- [ ] Create `mobile-app` crate with state structs
- [ ] Define `Platform` trait
- [ ] Implement `AndroidPlatform` (implements `Platform` trait)
- [ ] Create `mobile-ui` crate with egui integration
- [ ] Build library grid view
- [ ] Build develop view with basic adjustments (exposure, WB, contrast)
- [ ] Build export dialog
- [ ] Test end-to-end: import → edit → export

### Success Criteria
- [ ] App launches on Android emulator and physical device
- [ ] Photos import from gallery via MediaStore
- [ ] Basic edits (exposure, WB, contrast) apply and preview correctly
- [ ] Edited photos export back to gallery
- [ ] Sidecars persist edits between app launches
- [ ] App doesn't crash on 4GB RAM devices
- [ ] `cargo xtask arch-check` passes for all crates

### Dependencies
- Phase 1 (Design System) — for UI components
- Phase 2 (Engine Core) — for image processing
- Phase 3 (Engine GPU) — for rendering

### Milestone: MVP Demo
At the end of this phase, demo a working Android app that can import, edit,
and export photos. This validates the entire architecture.

---

## Phase 5: HDR Stacking (Weeks 17-24)

### Goal
Deliver the first computational photography feature — HDR bracket merging
with deghosting, fully functional on Android.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 5.1 | HDR merge engine | `hdr.rs` ported from CalibRaw |
| 5.2 | GPU HDR acceleration | WGSL shaders for HDR merge |
| 5.3 | Bracket detection | Auto-detect brackets from photo selection |
| 5.4 | Deghosting | Block-based motion detection |
| 5.5 | Merge UI | Frame picker, options dialog, progress view |
| 5.6 | `MergeService` | Merge orchestration in `mobile-app` |

### Tasks
- [ ] Port `hdr.rs` (HdrAccumulator) from CalibRaw
- [ ] Port `raw_merge.rs` (shared merge infrastructure)
- [ ] Port GPU HDR merge entry point
- [ ] Create HDR WGSL shaders (hdr_merge, hdr_deghost)
- [ ] Implement bracket detection from EXIF metadata
- [ ] Implement deghosting (block-based motion detection)
- [ ] Implement `MergeService` in `mobile-app`
- [ ] Implement `MergeState` for job tracking
- [ ] Build merge frame picker UI
- [ ] Build merge options dialog (deghost, align, denoise toggles)
- [ ] Build merge progress view
- [ ] Test with real bracket sets from 3+ cameras
- [ ] Verify GPU output matches CPU reference

### Success Criteria
- [ ] 3-frame and 5-frame brackets merge correctly
- [ ] Deghosting suppresses moving subjects
- [ ] Bracket auto-detection works for common bracket patterns
- [ ] Merge completes in < 10 seconds for 12MP brackets on mid-range device
- [ ] Merged output opens correctly in Develop view
- [ ] GPU and CPU merge produce identical output

### Dependencies
- Phase 4 (Android MVP) — needs working app infrastructure

### Milestone: First Computational Photography Feature
HDR merge is the first "wow" feature. Demo it publicly to validate market interest.

---

## Phase 6: Focus Stack + Panorama (Weeks 21-30)

### Goal
Deliver the remaining two core stacking pipelines — focus stacking and
panorama stitching.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 6.1 | Focus stack engine | `focus_stack.rs` + `pyramid.rs` |
| 6.2 | Panorama engine | 12 panorama submodules |
| 6.3 | GPU acceleration | WGSL shaders for both pipelines |
| 6.4 | Saliency maps | Focus stack saliency computation |
| 6.5 | Merge UI extensions | Focus/pano options, seam review |

### Tasks

#### Focus Stacking
- [ ] Port `focus_stack.rs` (FocusStack with Laplacian pyramid)
- [ ] Port `pyramid.rs` (Plane<T> decomposition)
- [ ] Port GPU focus stack entry point
- [ ] Create focus WGSL shaders (focus_saliency, focus_blend)
- [ ] Implement saliency map computation
- [ ] Implement focus bracket detection
- [ ] Build focus stack options UI

#### Panorama
- [ ] Port panorama features module (SIFT detection)
- [ ] Port panorama matching module (KD-tree)
- [ ] Port panorama camera solving module
- [ ] Port panorama projection module
- [ ] Port panorama seams module (max-flow graph cut)
- [ ] Port panorama blend module (multi-band)
- [ ] Port panorama exposure module
- [ ] Port panorama crop module
- [ ] Port GPU panorama compositing
- [ ] Create pano WGSL shaders (pano_warp, pano_blend)
- [ ] Build panorama options UI (projection picker)
- [ ] Build seam review UI

### Success Criteria
- [ ] Focus stack of 5 frames produces sharp-throughout image
- [ ] Panorama of 5+ frames stitches without visible seams
- [ ] Both pipelines work on GPU with output matching CPU reference
- [ ] Focus stack completes in < 15 seconds for 12MP frames
- [ ] Panorama completes in < 30 seconds for 5×12MP frames
- [ ] Merged outputs open correctly in Develop view

### Dependencies
- Phase 5 (HDR Stacking) — shares merge infrastructure

---

## Phase 7: iOS Platform (Weeks 25-36)

### Goal
Port the entire app to iOS, leveraging the shared codebase. By this phase,
~90% of the code should work unchanged on iOS.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 7.1 | iOS Xcode project | Project structure with Rust integration |
| 7.2 | C ABI bridge | Swift ↔ Rust communication |
| 7.3 | Storage bridge | Photos + FileProvider |
| 7.4 | `IosPlatform` | iOS implementation of `Platform` trait |
| 7.5 | iOS build scripts | Rust static library compilation |
| 7.6 | Safe area handling | Notch/Dynamic Island support |
| 7.7 | Feature parity | All Android features working on iOS |

### Tasks
- [ ] Create `ios/` Xcode project
- [ ] Create Rust build scripts (build_rust.sh, build_libraw.sh, build_lensfun.sh)
- [ ] Set up universal framework (device + simulator)
- [ ] Implement C ABI bridge in `mobile-ffi/src/ios/`
- [ ] Implement Photos framework import
- [ ] Implement FileProvider document picker
- [ ] Implement Photos export
- [ ] Implement `IosPlatform` (implements `Platform` trait)
- [ ] Implement safe area handling
- [ ] Implement swipe-back navigation
- [ ] Test all existing features on iOS (import, edit, export, HDR, focus, pano)
- [ ] Verify design tokens resolve correctly on iOS
- [ ] Verify GPU pipeline works on Metal
- [ ] Performance testing on various iPhone models

### Success Criteria
- [ ] App launches on iOS simulator and physical device
- [ ] All Phase 4-6 features work identically on iOS
- [ ] Design tokens resolve to iOS-appropriate values (44pt controls, etc.)
- [ ] GPU pipeline produces identical output on Metal vs Vulkan
- [ ] No iOS-specific crashes or memory issues
- [ ] App size < 100MB (before AI models)
- [ ] `cargo xtask arch-check` passes

### Dependencies
- Phase 4 (Android MVP) — validates the architecture
- Phase 5-6 (Stacking) — features to port

### Milestone: Cross-Platform Parity
Both iOS and Android apps have feature parity. This validates the ~90% code
sharing goal.

---

## Phase 8: Capture Integration (Weeks 31-42)

### Goal
Add in-app camera capture for brackets, panoramas, and focus stacks —
transforming the app from an editor to a capture-and-edit tool.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 8.1 | Camera2 bridge (Android) | RAW capture, exposure bracket, manual focus |
| 8.2 | AVFoundation bridge (iOS) | ProRAW capture, exposure bracket, manual focus |
| 8.3 | Sensor bridges | Gyroscope + accelerometer on both platforms |
| 8.4 | Capture UI | Bracket view, pano view, focus view |
| 8.5 | Guided capture | Overlap detection, level indicator, stability |
| 8.6 | `CaptureService` | Capture orchestration |

### Tasks

#### Android Camera
- [ ] Implement Camera2 RAW capture (`RAW_SENSOR`)
- [ ] Implement exposure bracket (`CONTROL_AE_EXPOSURE_COMPENSATION`)
- [ ] Implement manual focus (`LENS_FOCUS_DISTANCE`)
- [ ] Implement SensorManager bridge (gyroscope, accelerometer)

#### iOS Camera
- [ ] Implement AVFoundation ProRAW capture
- [ ] Implement exposure bracket (`exposureTargetBias`)
- [ ] Implement manual focus (`lensPosition`)
- [ ] Implement CoreMotion bridge

#### Shared Capture
- [ ] Implement `CaptureService` in `mobile-app`
- [ ] Implement `CaptureState` for session tracking
- [ ] Implement bracket config types
- [ ] Implement pano config types
- [ ] Implement focus config types
- [ ] Implement guided capture modules (pano_guide, level_guide, stability_guide)

#### Capture UI
- [ ] Build capture home view (mode picker)
- [ ] Build bracket capture view (live preview, filmstrip)
- [ ] Build panorama capture view (overlap guidance, auto-trigger)
- [ ] Build focus capture view (focus peaking, distance display)
- [ ] Build shared capture components (shutter button, mode selector)
- [ ] Implement focus peaking overlay (GPU shader)
- [ ] Implement level indicator
- [ ] Implement stability indicator

#### Live Previews
- [ ] Implement live HDR preview during bracket capture
- [ ] Implement live panorama preview during capture
- [ ] Create capture WGSL shaders (pano_overlay, level_indicator)

### Success Criteria
- [ ] HDR bracket capture works on both platforms (3/5/7 frames)
- [ ] Panorama guided capture detects overlap and auto-triggers
- [ ] Focus bracket capture with peaking works on both platforms
- [ ] Gyroscope data improves panorama stitching accuracy
- [ ] Capture-to-merge flow completes without user leaving the app
- [ ] RAW capture works on flagship devices (Pixel 7+, iPhone 12 Pro+)

### Dependencies
- Phase 7 (iOS Platform) — needs both platforms working

---

## Phase 9: New Stacking — Burst & Night (Weeks 39-48)

### Goal
Deliver the new stacking capabilities — burst super-resolution and night mode.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 9.1 | Super-resolution engine | Sub-pixel registration + reconstruction |
| 9.2 | Night mode engine | Temporal stacking + star trail removal |
| 9.3 | GPU acceleration | WGSL shaders for both |
| 9.4 | Capture integration | Burst capture, night capture modes |
| 9.5 | UI | Burst/night capture views, options |

### Tasks

#### Super-Resolution
- [ ] Implement sub-pixel registration module
- [ ] Implement shift-and-add reconstruction
- [ ] Implement motion artifact handling
- [ ] Create super_res WGSL shader
- [ ] Implement burst capture mode
- [ ] Build burst capture UI

#### Night Mode
- [ ] Implement temporal stacking module
- [ ] Implement star trail detection
- [ ] Implement hot pixel suppression
- [ ] Create night_stack WGSL shader
- [ ] Implement stability scoring
- [ ] Implement night capture mode
- [ ] Build night capture UI with stability indicator

### Success Criteria
- [ ] 2x super-resolution produces visibly sharper images than single frame
- [ ] Night mode reduces noise by >2x compared to single long exposure
- [ ] Star trails are minimized in night mode output
- [ ] Stability indicator accurately reflects camera shake
- [ ] Both features work on both platforms

### Dependencies
- Phase 8 (Capture Integration) — needs camera capture working

---

## Phase 10: AI, Polish & Release (Weeks 43-56)

### Goal
Integrate AI features, polish the app, and prepare for app store release.

### Deliverables

| # | Deliverable | Description |
|---|---|---|
| 10.1 | `mobile-ai` crate | ONNX Runtime integration |
| 10.2 | AI denoise | Greycard model integration |
| 10.3 | AI-assisted stacking | Ghost detection, quality assessment |
| 10.4 | AI-assisted capture | Scene detection, auto bracket |
| 10.5 | Performance optimization | Memory, battery, thermal |
| 10.6 | App store preparation | Screenshots, listings, privacy |
| 10.7 | Beta testing | TestFlight / Play Console beta |

### Tasks

#### AI Integration
- [ ] Set up `mobile-ai` crate with ONNX Runtime
- [ ] Implement model registry with download + SHA-256 verification
- [ ] Implement AI job scheduling with slot mechanism
- [ ] Port Greycard denoise integration
- [ ] Implement device capability detection
- [ ] Implement AI ghost detection for HDR
- [ ] Implement scene detection for auto-capture
- [ ] Implement auto bracket suggestion

#### Polish
- [ ] Performance profiling and optimization
- [ ] Memory leak detection and fixes
- [ ] Battery usage optimization
- [ ] Thermal throttling handling
- [ ] Accessibility audit (screen readers, dynamic type)
- [ ] Localization (i18n) for 10+ languages
- [ ] Onboarding flow
- [ ] Error handling and recovery
- [ ] Crash reporting integration

#### Release Preparation
- [ ] App store screenshots and listings
- [ ] Privacy policy and terms
- [ ] Beta testing via TestFlight and Play Console
- [ ] Bug fix cycle from beta feedback
- [ ] Performance benchmarking against competitors
- [ ] Security audit
- [ ] License compliance review (GPL-3.0)
- [ ] Release candidate build

### Success Criteria
- [ ] AI denoise works on-device with model download flow
- [ ] AI ghost detection improves HDR deghosting accuracy
- [ ] App meets performance targets (launch < 2s, edit response < 100ms)
- [ ] No memory leaks detected over 1-hour usage session
- [ ] Beta testing completed with < 5 critical bugs
- [ ] App store listings approved
- [ ] GPL-3.0 license compliance verified

### Dependencies
- Phase 9 (New Stacking) — all features complete

### Milestone: Public Release
App is released on both Apple App Store and Google Play Store.

---

## Summary Timeline

| Phase | Name | Weeks | Cumulative |
|---|---|---|---|
| 0 | Foundation | 1-4 | 4 |
| 1 | Design System | 3-8 | 8 |
| 2 | Engine Core | 5-12 | 12 |
| 3 | Engine GPU | 9-16 | 16 |
| 4 | Android MVP | 13-20 | 20 |
| 5 | HDR Stacking | 17-24 | 24 |
| 6 | Focus + Panorama | 21-30 | 30 |
| 7 | iOS Platform | 25-36 | 36 |
| 8 | Capture Integration | 31-42 | 42 |
| 9 | Burst + Night | 39-48 | 48 |
| 10 | AI + Polish + Release | 43-56 | 56 |

**Total**: ~56 weeks (13 months) with overlap between phases.

---

## Risk Matrix

| Risk | Phase | Impact | Mitigation |
|---|---|---|---|
| LibRaw/Lensfun build issues on mobile | 2, 4, 7 | High | Start native builds early, use CalibRaw's existing build scripts |
| wgpu/Metal compatibility issues | 3, 7 | High | Test on iOS early, maintain CPU fallback |
| Camera2 API fragmentation (Android) | 8 | Medium | Test on 5+ device brands, provide fallback capture mode |
| ProRAW limited to Pro models (iOS) | 8 | Medium | Fall back to HEIF/JPEG, communicate limitation clearly |
| App size with AI models | 10 | Medium | Download models on-demand, not bundled |
| GPL-3.0 license compatibility | 10 | High | Legal review early, consider dual-licensing |
| Performance on low-end devices | 4, 7 | Medium | Memory budgets, quality tiers, CPU fallback |
| Team knowledge of Rust/GPU | All | Medium | Training, pair programming, hire experienced engineers |

---

## Team Structure Recommendation

| Role | Count | Focus |
|---|---|---|
| Rust/Engine Lead | 1 | Architecture, engine crates, GPU pipeline |
| Rust Engineer | 1-2 | Engine porting, stacking modules, AI integration |
| Android Engineer | 1 | Camera2, JNI, Gradle, MediaStore |
| iOS Engineer | 1 | AVFoundation, C ABI, Xcode, Photos |
| UI/Design Engineer | 1 | Design tokens, component library, egui UI |
| QA Engineer | 0.5-1 | Testing, device lab, performance |

**Minimum viable team**: 3 engineers (1 Rust lead, 1 mobile generalist, 1 UI/engineer)
