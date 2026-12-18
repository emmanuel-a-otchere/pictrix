# UI Workflow Specification

## Purpose

Defines the complete user interface workflow for Pictrix — every screen,
navigation path, branch semantic, and state transition. This specification is the
authoritative reference for the `app-shell` crate (navigation + state management)
and the `mobile-ui` crate (screen rendering).

## Design Principles

1. **Mobile-first**: All workflows designed for touch-first interaction on 5-7" screens
2. **Platform-adaptive**: Shared navigation structure with platform-specific patterns
   (Android: back button + drawer; iOS: swipe-back + tab bar)
3. **Progressive disclosure**: Complex features revealed contextually, not all at once
4. **Capture-to-edit continuum**: Seamless flow from capture → stack → edit → export

---

## Screen Hierarchy

```
┌─────────────────────────────────────────────────────────────┐
│                        App Root                              │
│  ┌─────────────────────────────────────────────────────┐    │
│  │              Onboarding (first launch)               │    │
│  └─────────────────────────────────────────────────────┘    │
│                           │                                  │
│                           ▼                                  │
│  ┌─────────────────────────────────────────────────────┐    │
│  │                   Main Shell                         │    │
│  │  ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐   │    │
│  │  │ Library │ │ Capture │ │  Merge  │ │Settings │   │    │
│  │  │  (Tab1) │ │  (Tab2) │ │  (Tab3) │ │  (Tab4) │   │    │
│  │  └────┬────┘ └────┬────┘ └────┬────┘ └─────────┘   │    │
│  └───────┼───────────┼───────────┼────────────────────┘    │
│          │           │           │                          │
│          ▼           ▼           ▼                          │
│  ┌───────────┐ ┌───────────┐ ┌───────────┐                │
│  │  Develop  │ │  Capture  │ │   Merge   │                │
│  │  (push)   │ │  Modes    │ │  Result   │                │
│  └───────────┘ └───────────┘ └───────────┘                │
└─────────────────────────────────────────────────────────────┘
```

---

## Screen Inventory

### S0: Onboarding
**Route**: `/onboarding`
**Presented**: First launch only (persisted flag)
**Platform pattern**: Full-screen pager (both platforms)

| Element | Description |
|---|---|
| Welcome pager | 3-4 swipeable intro pages explaining core features |
| Permission primer | Pre-permission explanations before OS dialogs |
| Theme picker | Initial theme selection (previews all 6 themes) |
| Get Started button | Completes onboarding, navigates to Library |

**Branches**:
- If onboarding completed before → skip to Main Shell
- If permissions denied → show settings deep-link option

---

### S1: Library (Tab 1)
**Route**: `/library`
**Platform pattern**: Android = FAB for import; iOS = nav bar + button

| Element | Description |
|---|---|
| Photo grid | Thumbnail grid with multi-select |
| Filter bar | Filter by: All, RAW, HDR, Focus Stack, Panorama, Edited |
| Sort control | Date, name, rating |
| Selection mode | Tap-to-select, long-press for context menu |
| Import FAB | Opens document picker |
| Stack badges | Visual indicators on stacked photos (HDR/Focus/Pano/Burst/Night) |

**Branches**:
- Single tap → open Develop (S4)
- Long press → selection mode → multi-select action bar
- Multi-select + Merge button → Merge frame picker (S6)
- Import button → document picker → import progress → refresh grid
- Empty library → show import empty state with CTA

**Navigation**:
- → Develop (S4): tap photo
- → Merge Frame Picker (S6): multi-select + merge action
- → Capture (S2): switch tab
- → Settings (S8): switch tab

---

### S2: Capture (Tab 2)
**Route**: `/capture`
**Platform pattern**: Full-screen camera preview with mode selector

| Element | Description |
|---|---|
| Camera preview | Live camera feed (platform camera API) |
| Mode selector | Horizontal pager: Photo, HDR, Panorama, Focus, Burst, Night |
| Shutter button | Large center button with mode-specific behavior |
| Capture settings | Mode-specific settings panel (expandable) |
| Frame counter | Shows captured/total for bracket modes |
| Guide overlays | Mode-specific: level, grid, focus peaking, pano overlap |

**Capture Modes** (branch semantics):

| Mode | Shutter behavior | After capture |
|---|---|---|
| Photo | Single capture | → Develop (S4) |
| HDR | Starts bracket sequence (3/5/7 frames) | Auto → Merge progress (S7) |
| Panorama | Guided capture with overlap detection | Auto → Merge progress (S7) |
| Focus | Focus bracket sequence | Auto → Merge progress (S7) |
| Burst | Rapid burst capture | Auto → Merge progress (S7) |
| Night | Long-exposure stack | Auto → Merge progress (S7) |

**Branches**:
- Camera permission denied → show permission rationale + settings link
- Camera unavailable → show error + fallback to Library import
- Capture interrupted → offer resume or discard
- Mode switch during capture → confirm discard current session

**Navigation**:
- → Merge Progress (S7): after bracket/burst sequence completes
- → Develop (S4): after single photo capture
- → Library (S1): switch tab or back

---

### S3: Merge (Tab 3)
**Route**: `/merge`
**Purpose**: Hub for all stacking operations — select frames, configure, monitor

| Element | Description |
|---|---|
| Active jobs list | Running/queued merge operations with progress |
| New merge button | Opens frame picker (S6) |
| History | Completed merges with result thumbnails |
| Stack type filter | All, HDR, Focus, Panorama, Burst, Night |

**Branches**:
- No active jobs + no history → empty state with "Start New Merge" CTA
- Active job tap → Merge Progress detail (S7)
- History item tap → open result in Develop (S4)
- New merge → Frame Picker (S6)

**Navigation**:
- → Frame Picker (S6): new merge
- → Merge Progress (S7): tap active job
- → Develop (S4): tap completed result

---

### S4: Develop
**Route**: `/develop/:photoId`
**Presented**: Push navigation from Library or Capture
**Platform pattern**: Android = back button; iOS = swipe-back + nav bar

| Element | Description |
|---|---|
| Image viewport | Pan/zoom canvas with the photo |
| Histogram | Live histogram overlay (toggleable) |
| Adjustment panel | Bottom sheet with adjustment categories |
| Tool bar | Crop, rotate, masks, healing, AI tools |
| Compare button | Press-and-hold for before/after |
| Export button | Opens export dialog (S5) |
| Undo/redo | History navigation |
| Stack badge | If photo is a stack result, shows type + source frames |

**Adjustment Categories** (bottom sheet tabs):

| Tab | Contents |
|---|---|
| Light | Exposure, contrast, highlights, shadows, whites, blacks |
| Color | WB, temperature, tint, vibrance, saturation, HSL |
| Effects | Clarity, dehaze, vignette, grain |
| Detail | Sharpening, noise reduction, AI denoise |
| Optics | Lens corrections, perspective, chromatic aberration |
| Geometry | Crop, rotate, flip, perspective correction |
| Masks | Brush, gradient, radial, color range, AI subject |

**Branches**:
- Photo is RAW → show full adjustment panel
- Photo is JPEG/HEIF → limited adjustments (no WB, no recovery)
- Photo is stack result → show stack info panel + source frame comparison
- Crop tool active → viewport enters crop mode with overlay
- Mask tool active → viewport enters mask editing mode
- AI denoise tap → check model downloaded → download or apply

**Navigation**:
- ← Library (S1): back button/swipe
- → Export Dialog (S5): export button
- → Full Screen (S9): fullscreen toggle
- → Compare view: press-and-hold compare button

---

### S5: Export Dialog
**Route**: `/export/:photoId`
**Presented**: Modal sheet from Develop

| Element | Description |
|---|---|
| Format picker | JPEG, TIFF, PNG, HEIF |
| Quality slider | 1-100 (JPEG/HEIF only) |
| Resolution | Full, 50%, 25%, custom |
| Color space | sRGB, Display P3, Adobe RGB |
| Export button | Starts export job |
| Share option | Direct share after export |

**Branches**:
- Export completes → show success + share sheet option
- Export fails → show error + retry
- Low storage → warn before export

**Navigation**:
- ← Develop (S4): dismiss
- → Share sheet: after successful export (platform share)

---

### S6: Merge Frame Picker
**Route**: `/merge/pick`
**Presented**: Modal from Library (multi-select) or Merge tab

| Element | Description |
|---|---|
| Frame grid | Selectable thumbnails from library |
| Auto-detect | Button to auto-detect brackets from EXIF |
| Stack type | Segmented control: HDR, Focus, Panorama, Burst, Night |
| Frame order | Drag-to-reorder selected frames |
| Options summary | Shows detected bracket info (EV steps, focus distances) |
| Start Merge button | Validates and starts merge |

**Branches**:
- Auto-detect finds bracket → pre-select frames + set stack type
- Auto-detect finds nothing → manual selection mode
- Insufficient frames (< 2) → disable start button + hint
- Wrong stack type for frames → warning + suggestion
- Frames from different aspect ratios → warning for pano

**Navigation**:
- ← Library/Merge: cancel
- → Merge Progress (S7): start merge

---

### S7: Merge Progress
**Route**: `/merge/progress/:jobId`
**Presented**: Push or modal during merge operation

| Element | Description |
|---|---|
| Progress ring/bar | Overall progress with phase labels |
| Phase indicator | Aligning → Merging → Refining → Complete |
| Frame strip | Shows each frame with individual status |
| Cancel button | Cancels the merge job |
| Preview thumbnail | Live preview of result (when available) |
| Error display | If failed, shows error + retry option |

**Branches**:
- Merge completes → auto-navigate to result in Develop (S4)
- Merge fails → show error + retry/cancel options
- User cancels → confirm dialog → return to previous screen
- App backgrounded → continue in background with notification

**Navigation**:
- → Develop (S4): on completion (auto)
- ← previous screen: on cancel

---

### S8: Settings (Tab 4)
**Route**: `/settings`

| Element | Description |
|---|---|
| Appearance | Theme picker (6 themes), light/dark/auto |
| Capture | Default capture mode, bracket settings, RAW/JPEG |
| Processing | GPU/CPU toggle, quality tiers, memory limits |
| AI Models | Downloaded models, download new, storage usage |
| Storage | Library location, cache size, clear cache |
| Export | Default format, quality, location |
| About | Version, licenses, privacy policy |

**Branches**:
- Theme change → immediate preview + persist
- AI model download → progress + storage check
- Clear cache → confirm dialog
- GPU toggle → warning about performance impact

---

### S9: Full Screen View
**Route**: `/fullscreen/:photoId`
**Presented**: Modal from Develop

| Element | Description |
|---|---|
| Image | Full-screen image with pan/zoom |
| Minimal overlay | Tap to show/hide info overlay |
| Info overlay | Histogram, exposure info, stack badge |

**Branches**:
- Tap → toggle overlay visibility
- Swipe → next/previous photo in library
- Pinch → zoom

---

## Navigation Map

```
                    ┌──────────────┐
                    │  Onboarding  │
                    │     (S0)     │
                    └──────┬───────┘
                           │ first launch complete
                           ▼
    ┌──────────────────────────────────────────────────┐
    │                    Main Shell                     │
    │  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐
    │  │ Library  │  │ Capture  │  │  Merge   │  │ Settings │
    │  │   (S1)   │◄►│   (S2)   │◄►│   (S3)   │◄►│   (S8)   │
    │  └────┬─────┘  └────┬─────┘  └────┬─────┘  └──────────┘
    └───────┼─────────────┼─────────────┼─────────────────────┘
            │             │             │
            │ tap photo   │ capture     │ new merge
            │             │ complete    │
            ▼             ▼             ▼
    ┌──────────┐   ┌──────────┐   ┌──────────┐
    │ Develop  │   │  Merge   │   │  Frame   │
    │   (S4)   │   │ Progress │   │  Picker  │
    │          │   │   (S7)   │   │   (S6)   │
    └────┬─────┘   └────┬─────┘   └────┬─────┘
         │              │              │
         │ export       │ complete     │ start
         ▼              ▼              ▼
    ┌──────────┐   ┌──────────┐   ┌──────────┐
    │  Export  │   │ Develop  │   │  Merge   │
    │  (S5)    │   │   (S4)   │   │ Progress │
    │          │   │          │   │   (S7)   │
    └──────────┘   └──────────┘   └──────────┘
         │
         │ fullscreen
         ▼
    ┌──────────┐
    │Full Screen│
    │   (S9)   │
    └──────────┘
```

---

## Branch Semantics Reference

### Capture Mode Branches

| Condition | Branch | Destination |
|---|---|---|
| Single photo captured | Photo mode complete | Develop (S4) |
| Bracket sequence complete | All frames captured | Merge Progress (S7) |
| Capture interrupted | User cancels mid-sequence | Confirm → Capture (S2) or Library (S1) |
| Permission denied | Camera access rejected | Settings deep-link |
| Low storage | < 500MB available | Warning → manage storage |
| Device overheating | Thermal state critical | Pause capture + warning |

### Merge Type Detection Branches

| Frame pattern | Detected type | Confidence |
|---|---|---|
| Same focus, varying EV | HDR | High (EXIF) |
| Same EV, varying focus distance | Focus Stack | High (EXIF) |
| Overlapping FOV, same settings | Panorama | Medium (visual) |
| Rapid sequence, same settings | Burst | Medium (timing) |
| Long exposure, low light | Night | Low (EXIF + visual) |
| Mixed/unknown | Manual selection required | — |

### Develop Mode Branches

| Photo type | Available tools | Restrictions |
|---|---|---|
| RAW | All adjustments | None |
| JPEG/HEIF | Limited (no WB, no recovery) | Warning banner shown |
| HDR result | All + stack info | Source frame comparison |
| Focus stack result | All + depth map view | Focus plane inspection |
| Panorama result | All + seam review | Seam line overlay |

### Platform Navigation Branches

| Action | Android | iOS |
|---|---|---|
| Back from Develop | Hardware back button | Swipe from left edge |
| Back from modal | Back button or tap outside | Swipe down or tap outside |
| Tab switching | Bottom nav bar | Bottom tab bar |
| Drawer menu | Hive drawer (optional) | Not used |
| Full screen | Immersive mode | Full screen modal |

---

## State Management per Screen

| Screen | State Struct | Key Fields |
|---|---|---|
| S0 Onboarding | `OnboardingState` | `current_page`, `completed` |
| S1 Library | `LibraryState` | `photos`, `selection`, `filter`, `sort` |
| S2 Capture | `CaptureState` | `mode`, `frames_captured`, `session_active` |
| S3 Merge | `MergeListState` | `active_jobs`, `history` |
| S4 Develop | `DevelopState` | `photo_id`, `adjustments`, `active_tool`, `undo_stack` |
| S5 Export | `ExportState` | `format`, `quality`, `progress` |
| S6 Frame Picker | `FramePickerState` | `selected_frames`, `stack_type`, `detected_bracket` |
| S7 Merge Progress | `MergeProgressState` | `job_id`, `phase`, `progress`, `frame_statuses` |
| S8 Settings | `SettingsState` | `theme`, `capture_defaults`, `processing` |
| S9 Full Screen | `FullScreenState` | `photo_id`, `overlay_visible`, `zoom` |

---

## App-Shell Crate Responsibility

The `app-shell` crate implements:

1. **Navigation stack**: Push/pop/modal presentation management
2. **Tab bar state**: Active tab tracking and switching
3. **Route resolution**: Map routes to screen constructors
4. **Deep link handling**: Parse and dispatch external URLs
5. **State persistence**: Save/restore navigation state across launches
6. **Platform adaptation**: Android back button vs iOS swipe-back

The `app-shell` crate does NOT implement:
- Screen rendering (that's `mobile-ui`)
- Business logic (that's `mobile-app`)
- Design tokens (that's `design-tokens`)

---

## Stack

| Layer | Technology |
|---|---|
| Navigation | Custom stack-based navigator in `app-shell` |
| State | Plain Rust structs, owned by `mobile-app` |
| Screen rendering | egui in `mobile-ui` |
| Components | `design-components` crate |
| Platform patterns | Conditional compilation + `Platform` trait |

## Crate Boundaries

| Crate | May Depend On | Must Not Depend On |
|---|---|---|
| `app-shell` | `design-tokens` | egui, `mobile-*`, `design-components` |
| `mobile-ui` | `app-shell`, `design-components`, `mobile-app` | platform-specific crates |
