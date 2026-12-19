# Pictrix

Cross-platform (iOS + Android) computational photography app built on the
[CalibRaw](https://github.com/Duecki1/CalibRaw) Rust engine.

## Features

- **Multi-exposure (HDR) stacking** — merge bracketed exposures with deghosting
- **Multi-focal (focus) stacking** — Laplacian pyramid fusion for extended depth of field
- **Panorama stitching** — SIFT features, camera solving, seam finding, multi-band blending
- **Burst super-resolution** — sub-pixel registration for higher-resolution output
- **Night mode** — long-exposure stacking with star trail removal
- **Guided capture** — in-app camera for brackets, panoramas, and focus stacks

## Architecture

- **~90% code sharing** between iOS and Android
- **Three-tier design token system** — primitive → semantic → platform
- **Modular engine** following CalibRaw crate boundaries
- **Platform abstraction** via `Platform` trait

See [`openspec/PHASED_PLAN.md`](openspec/PHASED_PLAN.md) for the delivery plan.

## Project Structure

```
Pictrix/
├── Cargo.toml              # Workspace root
├── crates/
│   ├── design-tokens/      # Primitive + semantic design tokens
│   ├── design-tokens-android/  # Android platform overrides
│   ├── design-tokens-ios/      # iOS platform overrides
│   ├── design-components/      # Shared UI component library (planned)
│   ├── mobile-core/            # Engine: image models, RAW, color math (planned)
│   ├── mobile-gpu/             # Engine: wgpu pipelines, WGSL shaders (planned)
│   ├── mobile-ai/              # Engine: ONNX Runtime, AI models (planned)
│   ├── mobile-app/             # App coordination (planned)
│   ├── mobile-ffi/             # Platform bridges (planned)
│   └── mobile-ui/              # UI layer (planned)
├── android/                # Android Gradle project (planned)
├── ios/                    # iOS Xcode project (planned)
├── openspec/               # OpenSpec specifications
└── xtask/                  # Build tooling
```

## Building

```sh
# Build all crates
cargo build --workspace

# Run architecture checks
cargo xtask arch-check

# Run tests
cargo test --workspace
```

## Specification

This project uses [OpenSpec](https://openspec.dev/) for spec-driven development.
See [`openspec/README.md`](openspec/README.md) for details.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
