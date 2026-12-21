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

RAW decoding and lens-profile lookup require a C compiler, `pkg-config`, and
the LibRaw and Lensfun development files. On Debian or Ubuntu:

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config libraw-dev liblensfun-dev liblensfun-data-v1 libglib2.0-dev
```

For non-system or cross-compiled libraries, set `PICTRIX_LIBRAW_ROOT` and
`PICTRIX_LENSFUN_ROOT` to prefixes containing their headers, and set
`PICTRIX_LIBRAW_LIB_DIR` and `PICTRIX_LENSFUN_LIB_DIR` to their library
directories. For example, a staged Linux shared-library build can use:

```sh
export PICTRIX_LIBRAW_ROOT="$PWD/target/native-root/usr"
export PICTRIX_LIBRAW_LIB_DIR="$PICTRIX_LIBRAW_ROOT/lib/x86_64-linux-gnu"
export PICTRIX_LENSFUN_ROOT="$PICTRIX_LIBRAW_ROOT"
export PICTRIX_LENSFUN_LIB_DIR="$PICTRIX_LIBRAW_LIB_DIR"
export PICTRIX_LENSFUN_DB="$PICTRIX_LENSFUN_ROOT/share/lensfun/version_1"
export LD_LIBRARY_PATH="$PICTRIX_LIBRAW_LIB_DIR${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
```

`PICTRIX_LENSFUN_DB` is a runtime XML file or directory override; when it is
unset, Lensfun searches its standard database locations. The `PICTRIX_*_LINK_LIB`,
`PICTRIX_*_LINK_KIND`, and `PICTRIX_*_CXX_LIB` variables can override the
inferred library names, linkage, and C++ runtimes. Without staged roots, the
build script discovers both libraries through `pkg-config`.

The Lensfun API currently loads real profiles and matches RAW camera/lens
metadata. Applying distortion warps is a separate pipeline task.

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
