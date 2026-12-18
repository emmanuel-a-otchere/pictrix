# Design System Specification

## Purpose

Defines the design token hierarchy, component library, and theme system that ensures
visual consistency across iOS and Android while allowing platform-specific adaptations.
The design system is centrally controlled with each platform inheriting from a shared
token base.

## Requirements

### Requirement: Three-Tier Token Hierarchy
The design system SHALL organize tokens into three tiers: primitive tokens (raw values),
semantic tokens (purpose-driven mappings), and platform tokens (per-OS overrides).

#### Scenario: Token resolution
- GIVEN a semantic token reference (e.g., `surface.panel`)
- WHEN the token is resolved on Android in dark mode
- THEN the resolution walks: semantic → primitive → platform override (if any) → final value
- AND the result is a concrete color/spacing/radius value

#### Scenario: Platform override
- GIVEN a semantic token with a platform-specific override
- WHEN the token is resolved on that platform
- THEN the platform override value is returned instead of the shared default

### Requirement: Central Token Definition
All primitive and semantic tokens SHALL be defined in JSON files within the
`design-tokens` crate, code-generated to Rust constants at build time.

#### Scenario: Adding a new token
- GIVEN a designer adds a new color to `primitive.json`
- WHEN the project is rebuilt
- THEN the new token is available as a Rust constant in `design_tokens::primitive`
- AND no manual Rust code editing is required

### Requirement: Platform Token Inheritance
Each platform (Android, iOS) SHALL inherit all shared tokens and MAY override
specific tokens for platform conventions.

#### Scenario: Android control height
- GIVEN the shared semantic token `control.height` is 40dp
- WHEN resolved on Android
- THEN the value is 40dp (Android Material guideline)

#### Scenario: iOS control height
- GIVEN the shared semantic token `control.height` is 40dp
- WHEN resolved on iOS
- THEN the value is 44pt (Apple HIG guideline, platform override)

### Requirement: Theme System
The design system SHALL support multiple named themes (e.g., Obsidian Blue, Plain Grey Dark,
Porcelain) with light and dark mode variants.

#### Scenario: Theme switching
- GIVEN the user selects "Obsidian Blue" theme
- WHEN the theme is applied
- THEN all semantic tokens resolve to Obsidian Blue palette values
- AND the change is persisted across app restarts

#### Scenario: System dark mode
- GIVEN the device is in dark mode
- WHEN the app follows system theme
- THEN all semantic tokens resolve to their dark mode values

### Requirement: Component Library
The design system SHALL provide a reusable component library built on design tokens,
with shared components and platform-specific variants.

#### Scenario: Using a shared component
- GIVEN a `PrimaryButton` component in `design-components`
- WHEN used on either platform
- THEN it renders with the correct platform metrics (height, ripple, haptic)
- AND consumes tokens from the active theme

#### Scenario: Platform-specific component
- GIVEN an Android-specific `RippleEffect` component
- WHEN used on Android
- THEN it renders Material ripple animation on touch
- AND the component is not available on iOS

### Requirement: Photo Domain Tokens
The design system SHALL define semantic tokens specific to photo editing domains
(mask colors, channel colors, histogram colors, focus peaking colors, capture UI colors).

#### Scenario: Mask overlay color
- GIVEN a mask with combine mode "add"
- WHEN rendered on the canvas
- THEN the mask overlay uses `photo.maskAdd` token color
- AND the color differs between light and dark themes

### Requirement: Capture UI Tokens
The design system SHALL define semantic tokens for computational photography capture UI
(bracket indicators, panorama guides, focus peaking, shutter button states).

#### Scenario: Bracket capture indicator
- GIVEN an HDR bracket capture is in progress
- WHEN showing the bracket strip
- THEN active frames use `capture.bracketActive` token
- AND completed frames use `capture.bracketComplete` token

## Stack

| Layer | Technology |
|---|---|
| Token definition | JSON files in `design-tokens/tokens/` |
| Code generation | `build.rs` with `codegen.rs` → Rust constants |
| Token resolution | `TokenProvider` trait in `design-tokens` |
| Android overrides | `design-tokens-android` crate |
| iOS overrides | `design-tokens-ios` crate |
| Shared components | `design-components` crate (egui-based) |
| Android components | `design-components-android` crate |
| iOS components | `design-components-ios` crate |
| UI rendering | egui/eframe with wgpu backend |

## Crate Boundaries

| Crate | May Depend On | Must Not Depend On |
|---|---|---|
| `design-tokens` | std, serde | any other project crate |
| `design-tokens-android` | `design-tokens` | any other project crate |
| `design-tokens-ios` | `design-tokens` | any other project crate |
| `design-components` | `design-tokens`, egui | any `mobile-*` crate |
| `design-components-android` | `design-tokens`, `design-tokens-android`, `design-components` | any `mobile-*` crate |
| `design-components-ios` | `design-tokens`, `design-tokens-ios`, `design-components` | any `mobile-*` crate |
