# UI Workflow Delta

## ADDED Requirements

### Requirement: Screen Hierarchy
The app SHALL organize screens into a tab-based main shell (Library, Capture,
Merge, Settings) with push-navigation to detail screens (Develop, Export,
Merge Progress, Frame Picker, Full Screen).

#### Scenario: Tab navigation
- GIVEN the user is on any main tab
- WHEN the user taps a different tab
- THEN the shell switches to that tab
- AND the previous tab's state is preserved

#### Scenario: Push navigation
- GIVEN the user is on Library
- WHEN the user taps a photo
- THEN Develop is pushed onto the navigation stack
- AND the back action returns to Library with state intact

### Requirement: Capture Mode Branching
The capture screen SHALL branch behavior based on the selected capture mode,
with each mode having distinct shutter behavior and post-capture routing.

#### Scenario: HDR bracket capture
- GIVEN the user is in HDR capture mode
- WHEN the user taps the shutter
- THEN a bracket sequence starts (3/5/7 frames)
- AND on completion, auto-navigates to Merge Progress

#### Scenario: Single photo capture
- GIVEN the user is in Photo capture mode
- WHEN the user taps the shutter
- THEN a single frame is captured
- AND the app navigates to Develop with the captured photo

### Requirement: Merge Type Detection
The frame picker SHALL auto-detect the appropriate stack type from frame
metadata and visual analysis, with manual override available.

#### Scenario: EXIF bracket detection
- GIVEN frames with varying exposure compensation in EXIF
- WHEN auto-detect is triggered
- THEN HDR stack type is pre-selected
- AND frames are pre-ordered by EV value

#### Scenario: Manual override
- GIVEN auto-detect selected HDR
- WHEN the user changes stack type to Focus
- THEN the selection updates
- AND a warning shows if frames don't match the new type

### Requirement: Platform-Adaptive Navigation
Navigation patterns SHALL adapt to platform conventions while maintaining
a shared logical structure.

#### Scenario: Android back button
- GIVEN the user is on Develop (pushed from Library)
- WHEN the user presses the hardware back button
- THEN Develop is popped
- AND Library is shown with previous scroll position

#### Scenario: iOS swipe back
- GIVEN the user is on Develop (pushed from Library)
- WHEN the user swipes from the left edge
- THEN Develop is interactively popped
- AND Library is revealed underneath during the swipe

### Requirement: State Preservation
Each screen SHALL preserve its state when navigating away and restore it
when navigating back.

#### Scenario: Library scroll preservation
- GIVEN the user scrolled to position 500 in Library
- WHEN the user opens Develop and then goes back
- THEN Library is restored at scroll position 500

#### Scenario: Develop undo history
- GIVEN the user made 5 edits in Develop
- WHEN the user navigates to Export and then cancels
- THEN Develop is restored with all 5 edits and undo history intact
