# OpenSpec — Pictrix

This directory contains the specification for Pictrix, managed using
the [OpenSpec](https://openspec.dev/) framework.

## Quick Start

```bash
# Install OpenSpec CLI
curl -fsSL https://openspec.dev/cli/install.sh | sh

# Validate all specs
openspec validate --all

# List all capabilities
openspec list --specs

# Show a specific spec
openspec show design-system --type spec
```

## Directory Structure

```
openspec/
├── LIFECYCLE.md              # Spec lifecycle documentation
├── PHASED_PLAN.md            # Phased delivery plan (10 phases, ~13 months)
├── config.yaml               # Project configuration
├── specs/                    # SOURCE OF TRUTH — current behavior
│   ├── design-system/        # Design tokens, components, theming
│   ├── engine-core/          # Core engine (image models, RAW, color math)
│   ├── engine-gpu/           # GPU pipeline (wgpu, WGSL shaders)
│   ├── engine-ai/            # AI engine (ONNX Runtime, models)
│   ├── stacking-hdr/         # Multi-exposure stacking
│   ├── stacking-focus/       # Multi-focal stacking
│   ├── stacking-panorama/    # Panorama stitching
│   ├── stacking-burst/       # Super-resolution burst (NEW)
│   ├── stacking-night/       # Night mode stacking (NEW)
│   ├── capture-bracket/      # Exposure bracket capture
│   ├── capture-panorama/     # Guided panorama capture
│   ├── capture-focus/        # Focus bracket capture
│   ├── platform-android/     # Android platform layer
│   ├── platform-ios/         # iOS platform layer
│   └── app-coordination/     # App state, services, platform trait
├── changes/                  # PROPOSED modifications
│   ├── archive/              # Completed changes
│   └── init-project/         # Initial project setup change
├── schemas/
│   └── spec-driven/
│       └── schema.yaml       # Artifact definitions
└── templates/                # Document templates
    ├── proposal.md
    ├── spec.md
    ├── design.md
    └── tasks.md
```

## Spec Domains

| Domain | Description |
|---|---|
| `design-system` | Three-tier design tokens (primitive → semantic → platform), component library, theming |
| `engine-core` | Image models, color math, RAW decoding, sidecar format, pipeline modules |
| `engine-gpu` | wgpu device, WGSL shaders, rendering pipeline, memory management |
| `engine-ai` | ONNX Runtime, model registry, AI job scheduling, AI-assisted stacking |
| `stacking-hdr` | Multi-exposure bracket merging with deghosting |
| `stacking-focus` | Multi-focal stacking via Laplacian pyramids |
| `stacking-panorama` | Panorama stitching (SIFT, camera solving, seam finding, blending) |
| `stacking-burst` | Super-resolution from burst capture (NEW) |
| `stacking-night` | Night mode long-exposure stacking (NEW) |
| `capture-bracket` | Automatic exposure bracket capture via platform camera APIs |
| `capture-panorama` | Guided panorama capture with overlap detection and gyro assistance |
| `capture-focus` | Focus bracket capture with focus peaking |
| `platform-android` | Camera2 API, MediaStore/SAF, SensorManager, JNI bridge |
| `platform-ios` | AVFoundation, Photos/FileProvider, CoreMotion, C ABI bridge |
| `app-coordination` | State management, service layer, platform trait, job scheduling |

## Making a Change

1. **Propose**: Create `openspec/changes/<name>/proposal.md`
2. **Specify**: Create delta specs in `openspec/changes/<name>/specs/<capability>/spec.md`
3. **Design**: Create `openspec/changes/<name>/design.md`
4. **Tasks**: Create `openspec/changes/<name>/tasks.md`
5. **Apply**: Implement tasks, checking them off
6. **Archive**: Merge deltas into `openspec/specs/`, move change to `archive/`

See [LIFECYCLE.md](LIFECYCLE.md) for the complete lifecycle documentation.
