# Delta for Engine GPU Specification

## ADDED Requirements


## Purpose

Defines the GPU engine crate (`mobile-gpu`) — wgpu device management, WGSL compute
shader organization, the rendering pipeline, tiled export, and GPU-accelerated
stacking operations. Built on wgpu for cross-platform GPU abstraction
(Vulkan on Android, Metal on iOS).



### Requirement: Cross-Platform GPU Abstraction
The GPU engine SHALL use wgpu to abstract over Vulkan (Android) and Metal (iOS).
The same WGSL shaders SHALL compile and run on both platforms without modification.

#### Scenario: Shader compilation on Android
- GIVEN a WGSL compute shader
- WHEN the app runs on Android
- THEN the shader compiles to SPIR-V for Vulkan
- AND executes on the GPU

#### Scenario: Shader compilation on iOS
- GIVEN the same WGSL compute shader
- WHEN the app runs on iOS
- THEN the shader compiles to MSL for Metal
- AND executes on the GPU
- AND produces identical output to Android

### Requirement: Headless GPU Device
The GPU engine SHALL support headless device creation for background processing
(preview rendering, export, stacking) without requiring a window or surface.

#### Scenario: Background export
- GIVEN an export job started from the library
- WHEN the export runs on a worker thread
- THEN a headless wgpu device is used
- AND no window or surface is required
- AND the export completes without UI thread involvement

### Requirement: Shader Organization
WGSL shaders SHALL be organized by domain under `mobile-gpu/src/shaders/`:
core pipeline shaders, mask effect shaders, scene shaders, stacking shaders,
and capture shaders.

#### Scenario: Adding a stacking shader
- GIVEN a new GPU-accelerated stacking algorithm
- WHEN the WGSL shader is created
- THEN it is placed in `shaders/stack/`
- AND it is registered in the shader manager
- AND Rust/WGSL layout contracts are verified by `layout_contract_tests`

### Requirement: Memory Budget Management
The GPU engine SHALL enforce memory budgets for previews, exports, and stacking
operations. On memory-constrained devices, budgets SHALL be scaled against
available RAM.

#### Scenario: Constrained device preview
- GIVEN an Android device with 4GB RAM
- WHEN a preview pipeline is created
- THEN the working-set budget is RAM/8 (512MB)
- AND the admission limit is RAM/4 (1GB)
- AND pipeline resources are sized to fit

#### Scenario: Export tiling
- GIVEN a large RAW file that exceeds GPU memory
- WHEN export is performed
- THEN the image is processed in tiles
- AND each tile fits within the memory budget
- AND tiles are stitched into the final output

### Requirement: Merge Infrastructure
The GPU engine SHALL provide shared merge infrastructure (`raw_merge.rs`) used
by all stacking operations for source development, registration, and master writing.

#### Scenario: HDR merge using shared infrastructure
- GIVEN multiple RAW exposure bracket frames
- WHEN HDR merge is performed
- THEN each frame is developed through `SourceDeveloper`
- AND frames are registered via the shared alignment module
- AND the merged result is written as a float TIFF master

### Requirement: GPU Stacking Operations
The GPU engine SHALL provide GPU-accelerated stacking operations under
`pipeline/stack/` for HDR, focus stack, panorama, burst, and night mode.

#### Scenario: GPU-accelerated HDR merge
- GIVEN bracket frames uploaded as GPU textures
- WHEN GPU HDR merge runs
- THEN weight computation runs as a WGSL compute shader
- AND accumulation runs on GPU
- AND only the final merged result is read back to CPU

### Requirement: Render Tier System
The GPU engine SHALL support Draft and Final render tiers. Draft tier SHALL be used
during interactive dragging for responsiveness; Final tier SHALL be used for exports
and when dragging stops.

#### Scenario: Dragging a slider
- GIVEN the user is dragging an exposure slider
- WHEN preview updates are rendered
- THEN Draft tier is used (coarser detail, faster rendering)
- AND when the drag ends, Final tier is rendered
- AND Final output is bit-identical to a direct Final render

### Requirement: Program Cache
Compiled GPU programs SHALL be cached persistently across app sessions to avoid
recompilation on every launch.

#### Scenario: App restart
- GIVEN the app was previously used and programs were compiled
- WHEN the app restarts
- THEN cached programs are loaded from disk
- AND only new/changed programs need compilation

## Stack

| Component | Technology |
|---|---|
| GPU abstraction | wgpu 30 |
| Shader language | WGSL |
| Shader composition | naga_oil 0.23 |
| Shader validation | naga 30 (pinned fork) |
| Parallel CPU work | rayon |
| Memory management | Custom `memory/` module with budget tracking |

## Module Map

| Module | Responsibility |
|---|---|
| `device.rs` | Headless wgpu device creation |
| `pipeline/gpu.rs` | Main rendering pipeline (92KB) |
| `pipeline/gpu/` | Pipeline submodules (params, resources, work, etc.) |
| `pipeline/export.rs` | Tiled export |
| `pipeline/raw_merge.rs` | Shared merge infrastructure |
| `pipeline/hdr.rs` | GPU HDR merge entry point |
| `pipeline/focus_stack.rs` | GPU focus stack entry point |
| `pipeline/panorama_merge.rs` | GPU panorama compositing |
| `pipeline/stack/` | GPU stacking operations (NEW) |
| `pipeline/capture/` | GPU capture aids (NEW) |
| `shaders/` | Core WGSL shaders (40+ files) |
| `shaders/stack/` | Stacking WGSL shaders (NEW) |
| `shaders/capture/` | Capture WGSL shaders (NEW) |
| `memory/` | Memory budget management |
| `gpu_cache.rs` | Persistent program cache |

## Crate Boundaries

| Crate | May Depend On | Must Not Depend On |
|---|---|---|
| `mobile-gpu` | `mobile-core`, wgpu, naga, naga_oil | `mobile-ai`, `mobile-ui`, `mobile-ffi`, egui |
