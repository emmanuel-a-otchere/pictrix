# Delta for Panorama Stitching Specification

## ADDED Requirements


## Purpose

Defines the panorama stitching capability — combining multiple overlapping frames
shot by rotating the camera into a single wide-angle image. Reuses CalibRaw's
existing `panorama/` pipeline (Brown & Lowe / OpenCV approach) with mobile-specific
enhancements for guided capture and gyroscope assistance.



### Requirement: Feature Detection
The system SHALL detect SIFT keypoints in each frame for matching. Keypoints
SHALL be detected on undistorted luminance images.

#### Scenario: Keypoint detection
- GIVEN a RAW frame with lens correction applied
- WHEN panorama processing starts
- THEN the frame is reduced to an undistorted luminance image
- AND SIFT keypoints and descriptors are extracted
- AND a color thumbnail is kept for later compositing

### Requirement: Feature Matching
The system SHALL match keypoints between frame pairs using KD-tree search
with ratio test filtering.

#### Scenario: Adjacent frame matching
- GIVEN two overlapping frames
- WHEN feature matching runs
- THEN keypoints are matched via KD-tree nearest neighbor search
- AND matches are filtered by ratio test
- AND putative match pairs are recorded

### Requirement: Pair Verification
The system SHALL verify matched frame pairs using geometric constraints
(rotation model when focal length is known, homography otherwise).

#### Scenario: Known focal length verification
- GIVEN frames with focal length from EXIF metadata
- WHEN pair verification runs
- THEN matches are verified against the rotation model
- AND outlier matches are rejected

#### Scenario: Unknown focal length verification
- GIVEN frames without focal length metadata
- WHEN pair verification runs
- THEN matches are verified using homographies
- AND focal length is estimated from the matches

### Requirement: Camera Solving
The system SHALL solve every camera's orientation and focal length from
the verified match pairs.

#### Scenario: Camera orientation solving
- GIVEN verified match pairs between all frames
- WHEN camera solving runs
- THEN each camera's rotation matrix is estimated
- AND the focal length is refined
- AND the solution minimizes reprojection error

### Requirement: Projection Selection
The system SHALL support multiple projection types: auto, spherical, cylindrical,
and perspective. Auto SHALL select the best projection based on the frames' coverage.

#### Scenario: Auto projection selection
- GIVEN frames covering a wide horizontal field of view
- WHEN auto projection is selected
- THEN cylindrical or spherical projection is chosen
- AND the result has natural-looking geometry

#### Scenario: Manual projection selection
- GIVEN the user selects "Perspective" projection
- WHEN panorama is solved
- THEN perspective (rectilinear) projection is used
- AND straight lines remain straight

### Requirement: Exposure Balancing
The system SHALL balance exposure across frames on a coarse grid to minimize
brightness differences at seams.

#### Scenario: Exposure balancing
- GIVEN frames with slightly different exposures
- WHEN panorama solving runs
- THEN exposure gains are computed on a coarse grid
- AND frames are normalized to a common exposure
- AND seam visibility is reduced

### Requirement: Seam Finding
The system SHALL find optimal seam paths between frames using max-flow graph cut
on a coarse grid, minimizing visible transitions.

#### Scenario: Seam placement
- GIVEN overlapping frames with exposure-balanced overviews
- WHEN seam finding runs
- THEN max-flow graph cut determines optimal seam paths
- AND seams follow low-detail areas where transitions are least visible

### Requirement: Multi-Band Blending
The system SHALL blend across seams using multi-band (Laplacian pyramid)
blending to hide remaining differences.

#### Scenario: Seam blending
- GIVEN frames with seams placed
- WHEN compositing runs
- THEN multi-band blending is applied across each seam
- AND the blend width is proportional to panorama size (5%)
- AND no visible seam line appears in the output

### Requirement: Largest Rectangle Crop
The system SHALL crop the panorama to the largest rectangle fully covered
by all frames.

#### Scenario: Automatic cropping
- GIVEN a solved panorama with irregular coverage edges
- WHEN cropping runs
- THEN the largest fully-covered rectangle is found
- AND the output is cropped to that rectangle
- AND no empty/black regions appear in the output

### Requirement: Guided Panorama Capture (NEW)
The system SHALL provide guided panorama capture with real-time overlap
detection, direction guidance, and optional auto-trigger.

#### Scenario: Guided capture with auto-trigger
- GIVEN the user starts a guided panorama capture
- WHEN the camera is panned to achieve sufficient overlap with the previous frame
- THEN the next frame is auto-captured
- AND the overlap percentage is shown in real-time
- AND direction arrows guide the user

#### Scenario: Gyroscope-assisted capture
- GIVEN a device with gyroscope
- WHEN guided panorama capture is active
- THEN gyroscope data provides rotation priors for the solver
- AND capture direction is detected automatically
- AND leveling guidance is shown

### Requirement: Live Panorama Preview (NEW)
The system SHALL render a live panorama preview during capture, showing
frames composited so far on the projection plane.

#### Scenario: Live preview during capture
- GIVEN 3 frames captured so far in a panorama session
- WHEN the live preview is active
- THEN the 3 frames are warped and blended on the projection plane
- AND the preview updates as each new frame is captured
- AND the user can see coverage gaps

### Requirement: Tiled Compositing
The system SHALL composite the panorama in tiles/strips to handle outputs
larger than available GPU memory.

#### Scenario: Large panorama compositing
- GIVEN a panorama that exceeds GPU memory limits
- WHEN compositing runs
- THEN the output is rendered in horizontal strips
- AND each strip fits within the memory budget
- AND strips are written sequentially to the output TIFF

### Requirement: Merge Output Format
The merged panorama SHALL be saved as a floating-point TIFF in linear
Rec.2020 color space, or as a 16-bit TIFF for rendered (non-RAW) sources.

#### Scenario: RAW panorama output
- GIVEN RAW source frames
- WHEN the panorama is saved
- THEN a float32 TIFF is written in linear Rec.2020

#### Scenario: Rendered panorama output
- GIVEN JPEG source frames
- WHEN the panorama is saved
- THEN a 16-bit TIFF is written (display-referred)

## Stack

| Component | Technology | Module |
|---|---|---|
| Feature detection | SIFT (custom CPU implementation) | `mobile-core/src/pipeline/panorama/features.rs` |
| Feature matching | KD-tree + ratio test | `mobile-core/src/pipeline/panorama/matching.rs` |
| Camera solving | Bundle adjustment | `mobile-core/src/pipeline/panorama/camera.rs` |
| Projection | Spherical, cylindrical, perspective | `mobile-core/src/pipeline/panorama/projection.rs` |
| Seam finding | Max-flow graph cut | `mobile-core/src/pipeline/panorama/seams.rs`, `maxflow.rs` |
| Blending | Multi-band (Laplacian pyramid) | `mobile-core/src/pipeline/panorama/blend.rs` |
| Exposure balancing | Coarse grid optimization | `mobile-core/src/pipeline/panorama/exposure.rs` |
| Cropping | Largest rectangle algorithm | `mobile-core/src/pipeline/panorama/crop.rs` |
| GPU compositing | wgpu compute shaders | `mobile-gpu/src/pipeline/panorama_merge.rs` |
| Guided capture (NEW) | Overlap detection + gyro | `mobile-core/src/pipeline/guided/pano_guide.rs` |
| Live preview (NEW) | GPU warp + blend | `mobile-gpu/src/pipeline/capture/live_pano.rs` |
| GPU warp shader (NEW) | WGSL compute | `mobile-gpu/src/shaders/stack/pano_warp.wgsl` |
| GPU blend shader (NEW) | WGSL compute | `mobile-gpu/src/shaders/stack/pano_blend.wgsl` |

## Algorithm Reference

- **Overall pipeline**: Brown & Lowe, "Automatic Panoramic Image Stitching using Invariant Features", IJCV 2007 (as OpenCV's stitching module implements it)
- **Details**: Hugin and Enblend
- **Seam finding**: Max-flow graph cut (Kolmogorov & Zabih)
- **Blending**: Multi-band blending (Burt & Adelson)
- **Seam grid resolution**: Enblend's default `--coarse-mask` factor (8.0)
- **Blend strength**: OpenCV default (5% of panorama size)
