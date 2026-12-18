# Delta for Design System

## Purpose

Defines the design token hierarchy, component library, and theme system for
cross-platform visual consistency with platform-specific adaptations.

## ADDED Requirements

### Requirement: Three-Tier Token Hierarchy
The design system SHALL organize tokens into three tiers: primitive tokens
(raw values), semantic tokens (purpose-driven mappings), and platform tokens
(per-OS overrides).

#### Scenario: Token resolution
- GIVEN a semantic token reference (e.g., `surface.panel`)
- WHEN the token is resolved on Android in dark mode
- THEN the resolution walks: semantic → primitive → platform override (if any) → final value
- AND the result is a concrete color/spacing/radius value

### Requirement: Central Token Definition
All primitive and semantic tokens SHALL be defined in JSON files within the
`design-tokens` crate, code-generated to Rust constants at build time.

#### Scenario: Adding a new token
- GIVEN a designer adds a new color to `primitive.json`
- WHEN the project is rebuilt
- THEN the new token is available as a Rust constant
- AND no manual Rust code editing is required

### Requirement: Platform Token Inheritance
Each platform (Android, iOS) SHALL inherit all shared tokens and MAY override
specific tokens for platform conventions.

#### Scenario: Platform-specific control height
- GIVEN the shared semantic token `control.height`
- WHEN resolved on Android
- THEN the value is 40dp (Material guideline)
- WHEN resolved on iOS
- THEN the value is 44pt (Apple HIG guideline)

### Requirement: Theme System
The design system SHALL support multiple named themes with light and dark
mode variants.

#### Scenario: Theme switching
- GIVEN the user selects "Obsidian Blue" theme
- WHEN the theme is applied
- THEN all semantic tokens resolve to Obsidian Blue palette values
- AND the change is persisted across app restarts

### Requirement: Component Library
The design system SHALL provide a reusable component library built on design
tokens, with shared components and platform-specific variants.

#### Scenario: Shared component on both platforms
- GIVEN a `PrimaryButton` component in `design-components`
- WHEN used on either platform
- THEN it renders with the correct platform metrics
- AND consumes tokens from the active theme

### Requirement: Photo Domain Tokens
The design system SHALL define semantic tokens specific to photo editing
domains (mask colors, channel colors, histogram colors, capture UI colors).

#### Scenario: Mask overlay color
- GIVEN a mask with combine mode "add"
- WHEN rendered on the canvas
- THEN the mask overlay uses `photo.maskAdd` token color
- AND the color differs between light and dark themes
