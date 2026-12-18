# OpenSpec Lifecycle — Pictrix

This document describes how specifications for Pictrix are created,
evolved, implemented, and archived using the OpenSpec framework.

## Framework

This project uses [OpenSpec](https://openspec.dev/) — a lightweight spec-driven
development framework. The default `spec-driven` schema is used with project-specific
extensions documented below.

## Directory Structure

```
openspec/
├── config.yaml              # Project configuration and context
├── specs/                   # SOURCE OF TRUTH — how the system currently behaves
│   ├── design-system/
│   │   └── spec.md
│   ├── engine-core/
│   │   └── spec.md
│   ├── engine-gpu/
│   │   └── spec.md
│   ├── engine-ai/
│   │   └── spec.md
│   ├── stacking-hdr/
│   │   └── spec.md
│   ├── stacking-focus/
│   │   └── spec.md
│   ├── stacking-panorama/
│   │   └── spec.md
│   ├── stacking-burst/
│   │   └── spec.md
│   ├── stacking-night/
│   │   └── spec.md
│   ├── capture-bracket/
│   │   └── spec.md
│   ├── capture-panorama/
│   │   └── spec.md
│   ├── capture-focus/
│   │   └── spec.md
│   ├── platform-android/
│   │   └── spec.md
│   ├── platform-ios/
│   │   └── spec.md
│   └── app-coordination/
│       └── spec.md
├── changes/                 # PROPOSED modifications (work in progress)
│   ├── archive/             # Completed changes (historical record)
│   └── <change-name>/       # Active change folder
│       ├── .openspec.yaml   # Change metadata
│       ├── proposal.md      # Why and what
│       ├── specs/           # Delta specs (ADDED/MODIFIED/REMOVED)
│       │   └── <capability>/
│       │       └── spec.md
│       ├── design.md        # How (technical approach)
│       └── tasks.md         # Implementation checklist
├── schemas/
│   └── spec-driven/
│       └── schema.yaml      # Artifact definitions and dependencies
└── templates/               # Custom document templates
    ├── proposal.md
    ├── spec.md
    ├── design.md
    └── tasks.md
```

## Spec Lifecycle

```
┌─────────────────────────────────────────────────────────────────┐
│                    OPENSPEC LIFECYCLE                            │
│                                                                  │
│  ┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐  │
│  │  PROPOSE │───►│  SPECIFY │───►│  DESIGN  │───►│   TASKS  │  │
│  │          │    │          │    │          │    │          │  │
│  │proposal.md    │delta     │    │design.md │    │tasks.md  │  │
│  │          │    │specs/    │    │          │    │          │  │
│  └──────────┘    └──────────┘    └──────────┘    └────┬─────┘  │
│                                                       │         │
│  ┌──────────┐                                       ▼         │
│  │  ARCHIVE │◄────────────────────────────────┌──────────┐    │
│  │          │                                 │  APPLY   │    │
│  │merge     │                                 │          │    │
│  │deltas    │                                 │implement │    │
│  │into      │                                 │tasks.md  │    │
│  │specs/    │                                 └──────────┘    │
│  └──────────┘                                               │
│       │                                                      │
│       ▼                                                      │
│  ┌──────────┐                                               │
│  │ specs/   │  ◄── Updated source of truth                  │
│  │ (grown)  │                                               │
│  └──────────┘                                               │
│                                                                  │
└─────────────────────────────────────────────────────────────────┘
```

### Phase 1: Propose

Create a new change folder with a `proposal.md` that answers:
- **Why**: What problem does this solve? Why now?
- **What Changes**: Specific new capabilities, modifications, or removals
- **Capabilities**: Which spec domains are affected (new or modified)
- **Impact**: Affected code, APIs, dependencies, systems

```
openspec/changes/<change-name>/proposal.md
```

### Phase 2: Specify (Delta Specs)

Create delta spec files describing **what behavior changes**:

```
openspec/changes/<change-name>/specs/<capability>/spec.md
```

Delta specs use three section types:

| Section | Meaning | On Archive |
|---|---|---|
| `## ADDED Requirements` | New behavior | Appended to main spec |
| `## MODIFIED Requirements` | Changed behavior | Replaces existing requirement |
| `## REMOVED Requirements` | Deprecated behavior | Deleted from main spec |

Each requirement uses RFC 2119 keywords (SHALL, MUST, SHOULD, MAY) and
includes testable scenarios in Given/When/Then format.

### Phase 3: Design

Create `design.md` capturing the technical approach:

```
openspec/changes/<change-name>/design.md
```

Sections:
- **Technical Approach**: High-level strategy
- **Architecture Decisions**: Key decisions with rationale
- **Stack**: Technologies, frameworks, libraries
- **Data Flow**: How data moves through the system
- **File Changes**: Files created, modified, deleted
- **Alternatives Considered**: Other approaches and why they were rejected
- **Open Questions**: Genuinely deferrable unknowns

### Phase 4: Tasks

Create `tasks.md` with a checkable implementation checklist:

```
openspec/changes/<change-name>/tasks.md
```

Tasks are grouped, numbered, and each states how to verify completion.

### Phase 5: Apply

Implement the tasks in `tasks.md`, checking them off as completed.
Update artifacts as understanding deepens during implementation.

### Phase 6: Archive

When all tasks are complete:
1. Delta specs merge into `openspec/specs/` (the source of truth)
2. The change folder moves to `openspec/changes/archive/YYYY-MM-DD-<name>/`
3. All artifacts are preserved for historical context

## Requirement Description Format

Every requirement in a spec follows this structure:

```markdown
### Requirement: <Short descriptive name>
<std::text>The system SHALL/MUST/SHOULD/MAY <behavior description>.</std::text>

#### Scenario: <Happy path scenario name>
- GIVEN <precondition>
- WHEN <action or event>
- THEN <expected outcome>
- AND <additional outcome>

#### Scenario: <Edge case scenario name>
- GIVEN <precondition>
- WHEN <action or event>
- THEN <expected outcome>

#### Scenario: <Error condition scenario name>
- GIVEN <precondition>
- WHEN <action or event>
- THEN <error outcome>
- AND <recovery behavior>
```

### RFC 2119 Keywords

| Keyword | Meaning | Usage in This Project |
|---|---|---|
| **SHALL** / **MUST** | Absolute requirement | Core behavior that must exist |
| **SHOULD** | Recommended | Strongly preferred, exceptions allowed |
| **MAY** | Optional | Nice-to-have, genuinely optional |
| **SHALL NOT** / **MUST NOT** | Absolute prohibition | Behavior that must never occur |
| **SHOULD NOT** | Not recommended | Discouraged but not forbidden |

### What Belongs in a Spec (Requirements)

- Observable behavior users or downstream systems rely on
- Inputs, outputs, and error conditions
- External constraints (security, privacy, reliability, compatibility)
- Scenarios that can be tested or explicitly validated

### What Does NOT Belong in a Spec

- Internal class/function names
- Library or framework choices (these go in `design.md`)
- Step-by-step implementation details (these go in `tasks.md`)
- Detailed execution plans

**Quick test:** If the implementation can change without changing externally
visible behavior, it likely does not belong in the spec.

## Stack and Architecture Documentation

Architecture and stack decisions are documented in two places:

### 1. In `design.md` (per-change)

Each change's `design.md` documents the technical approach for that specific
change, including stack choices and architecture decisions.

### 2. In `openspec/specs/` (source of truth)

The following spec domains capture architectural requirements:

| Spec Domain | Architecture Concern |
|---|---|
| `design-system/` | Design token hierarchy, component library, platform inheritance |
| `engine-core/` | Core engine crate boundaries, module ownership, data models |
| `engine-gpu/` | GPU pipeline architecture, shader organization, memory management |
| `engine-ai/` | AI model integration, ONNX Runtime, model registry |
| `app-coordination/` | App state management, service layer, platform abstraction |
| `platform-android/` | Android-specific bridge, camera API, storage |
| `platform-ios/` | iOS-specific bridge, camera API, storage |

### Stack Summary

| Layer | Technology | Spec Domain |
|---|---|---|
| Engine core | Rust, LibRaw, Rawler | `engine-core/` |
| GPU compute | wgpu, WGSL | `engine-gpu/` |
| AI inference | ONNX Runtime (`ort` crate) | `engine-ai/` |
| UI framework | egui/eframe | `design-system/` |
| Design tokens | JSON → Rust codegen | `design-system/` |
| Android shell | Kotlin/Java, Camera2 API, JNI | `platform-android/` |
| iOS shell | Swift, AVFoundation, C ABI | `platform-ios/` |
| Build (Android) | Gradle, cargo-ndk, CMake | `platform-android/` |
| Build (iOS) | Xcode, cargo-lipo | `platform-ios/` |
| App coordination | Rust (no egui) | `app-coordination/` |

## Capability Map

The following capabilities (spec domains) are defined for this project:

### Design & UI
- **`design-system`** — Design token hierarchy (primitive → semantic → platform),
  component library, theme system, platform-specific overrides

### Engine
- **`engine-core`** — Core image models, color math, RAW loading, sidecar format,
  pipeline module ownership
- **`engine-gpu`** — wgpu device management, WGSL shader organization, tiled
  rendering, memory budget management
- **`engine-ai`** — ONNX Runtime integration, model registry, AI job scheduling,
  device capability detection

### Stacking (Computational Photography)
- **`stacking-hdr`** — Multi-exposure bracket merging with deghosting
- **`stacking-focus`** — Multi-focal stack merging via Laplacian pyramids
- **`stacking-panorama`** — Panorama stitching with SIFT, camera solving, seam finding
- **`stacking-burst`** — Super-resolution from burst capture (NEW)
- **`stacking-night`** — Night mode long-exposure stacking (NEW)

### Capture
- **`capture-bracket`** — Exposure bracket capture via platform camera APIs
- **`capture-panorama`** — Guided panorama capture with overlap detection
- **`capture-focus`** — Focus bracket capture with peaking assistance

### Platform
- **`platform-android`** — Android camera bridge (Camera2), storage (MediaStore/SAF),
  sensors (SensorManager), JNI interface
- **`platform-ios`** — iOS camera bridge (AVFoundation), storage (FileProvider/Photos),
  sensors (CoreMotion), C ABI interface

### Coordination
- **`app-coordination`** — App state management, service layer, platform trait
  abstraction, job scheduling, merge/capture orchestration

## Change Naming Convention

Changes are named using kebab-case with a verb prefix:

| Prefix | Usage | Example |
|---|---|---|
| `add-` | New capability | `add-night-mode-stacking` |
| `modify-` | Change existing behavior | `modify-hdr-deghost-algorithm` |
| `remove-` | Remove capability | `remove-legacy-demosaic` |
| `fix-` | Bug fix | `fix-pano-seam-artifact` |
| `refactor-` | Internal restructuring (skip_specs) | `refactor-gpu-memory-pool` |
| `docs-` | Documentation only (skip_specs) | `docs-api-reference` |

## Validation

Run validation before archiving:

```bash
openspec validate <change-name>       # Validate a specific change
openspec validate --all               # Validate all active changes
```

Validation checks:
- Delta spec format compliance (ADDED/MODIFIED/REMOVED headers)
- Requirement format (### Requirement: header)
- Scenario format (#### Scenario: header with GIVEN/WHEN/THEN)
- Capability path consistency between proposal and delta specs
- Task checkbox format for apply tracking
