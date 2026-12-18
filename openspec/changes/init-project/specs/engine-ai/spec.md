# Delta for Engine AI Specification

## ADDED Requirements


## Purpose

Defines the AI engine crate (`mobile-ai`) — ONNX Runtime integration, model registry,
AI job scheduling, device capability detection, and AI-powered features including
denoise, object removal, subject masking, and AI-assisted stacking.



### Requirement: On-Device Inference
All AI inference SHALL run entirely on-device. No image data SHALL leave the device.
Models SHALL be downloaded once (with user consent), verified by SHA-256, and cached.

#### Scenario: First-time model download
- GIVEN a user enables AI denoise for the first time
- WHEN the model is not yet downloaded
- THEN a consent dialog is shown
- AND if accepted, the model is downloaded and SHA-256 verified
- AND the model is cached for offline use

#### Scenario: Offline operation
- GIVEN AI models are already downloaded
- WHEN the device is offline
- THEN all AI features continue to work
- AND no network requests are made

### Requirement: ONNX Runtime Integration
The AI engine SHALL use ONNX Runtime via the `ort` crate for model inference.
The runtime SHALL support CPU and GPU (where available) execution providers.

#### Scenario: GPU inference
- GIVEN a device with sufficient GPU memory
- WHEN an AI model runs
- THEN the GPU execution provider is used
- AND inference is faster than CPU

#### Scenario: CPU fallback
- GIVEN a device without sufficient GPU memory
- WHEN an AI model runs
- THEN the CPU execution provider is used
- AND the user is informed of the fallback

### Requirement: Model Registry
The AI engine SHALL maintain a registry of available models with metadata
(name, version, size, SHA-256, capabilities, minimum device requirements).

#### Scenario: Model discovery
- GIVEN the app starts
- WHEN the model registry is initialized
- THEN all available models are listed with their metadata
- AND downloaded models are distinguished from available-for-download models

### Requirement: AI Job Scheduling
AI inference jobs SHALL run on dedicated worker threads with a process-wide
slot mechanism ensuring only one model load unit runs at a time.

#### Scenario: Concurrent AI requests
- GIVEN two AI features are requested simultaneously
- WHEN both try to run inference
- THEN the first acquires the model slot
- AND the second waits until the slot is released
- AND jobs run sequentially, not concurrently

### Requirement: Device Capability Detection
The AI engine SHALL detect device capabilities (available RAM, GPU memory,
compute units) and use them to determine which AI quality tiers are suitable.

#### Scenario: Quality tier selection
- GIVEN a device with 6GB RAM
- WHEN AI denoise quality is auto-selected
- THEN "Fast" quality (9.2MB model) is recommended
- AND "Best" quality (37.8MB model) is shown as available but may be slow

### Requirement: AI-Assisted Stacking
The AI engine SHALL provide AI-powered assistance for stacking operations
under `models/stack/`: ghost detection, alignment refinement, and quality assessment.

#### Scenario: AI ghost detection
- GIVEN an HDR bracket with a moving person
- WHEN AI ghost detection runs
- THEN the person is identified via segmentation
- AND a ghost mask is generated for deghosting
- AND the result is more accurate than pixel-difference methods

### Requirement: AI-Assisted Capture
The AI engine SHALL provide AI-powered capture assistance under `models/capture/`:
scene detection, auto bracket suggestion, and stability prediction.

#### Scenario: Scene detection
- GIVEN a camera preview frame
- WHEN scene detection runs
- THEN the scene is classified (landscape, portrait, night, macro, action)
- AND optimal capture settings are suggested

## Stack

| Component | Technology |
|---|---|
| Inference runtime | ONNX Runtime 1.22+ via `ort` 2.0.0-rc.12 |
| Model format | ONNX |
| GPU provider | WebGPU plugin (desktop), NNAPI (Android), CoreML (iOS) |
| Model verification | SHA-256 via `ring` crate |
| Download | `ureq` with rustls |
| Job scheduling | Custom slot mechanism with `std::sync` |

## Model Map

| Model | Size | Purpose | Module |
|---|---|---|---|
| Greycard Fast | 9.2 MB | AI denoise (fast) | `models/denoise/` |
| Greycard Best | 37.8 MB | AI denoise (quality) | `models/denoise/` |
| BiRefNet | varies | Subject/background masking | `models/` |
| SAM 2.1 | varies | Click-to-select objects | `models/object/` |
| Big-LaMa | varies | AI object removal | `models/remove/lama/` |
| Distill-Any-Depth | varies | Depth estimation | `models/scene/` (NEW) |
| Ghost segmentation | varies | AI ghost detection | `models/stack/ghost_detect.rs` (NEW) |
| Scene classifier | varies | Scene mode detection | `models/capture/scene_detect.rs` (NEW) |

## Module Map

| Module | Responsibility |
|---|---|
| `config.rs` | AI configuration and device capabilities |
| `jobs.rs` | AI job worker spawning |
| `slot.rs` | Process-wide model session slot |
| `runtime/` | ONNX Runtime loading and provider management |
| `registry/` | Model table, downloads, installation |
| `placement/` | CPU/GPU placement, memory admission, quirks |
| `models/denoise/` | Greycard denoise |
| `models/object/` | SAM 2.1 object selection |
| `models/remove/` | LaMa inpainting, retouch |
| `models/stack/` | AI-assisted stacking (NEW) |
| `models/capture/` | AI-assisted capture (NEW) |
| `run_times.rs` | Measured model run times per device |
| `suitability.rs` | Quality tier suitability ratings |

## Crate Boundaries

| Crate | May Depend On | Must Not Depend On |
|---|---|---|
| `mobile-ai` | `mobile-core`, `mobile-gpu`, `ort` | `mobile-ui`, `mobile-ffi`, egui |
