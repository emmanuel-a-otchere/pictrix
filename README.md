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

RAW decoding requires a C compiler, `pkg-config`, and the LibRaw development
files. On Debian or Ubuntu:

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config libraw-dev
```

For a non-system or cross-compiled LibRaw, set `PICTRIX_LIBRAW_ROOT` to a
prefix containing `include/libraw/libraw.h` (or `include/libraw.h`) and set
`PICTRIX_LIBRAW_LIB_DIR` to its library directory. For example, a staged Linux
shared-library build can use:

```sh
export PICTRIX_LIBRAW_ROOT="$PWD/target/native-root/usr"
export PICTRIX_LIBRAW_LIB_DIR="$PICTRIX_LIBRAW_ROOT/lib/x86_64-linux-gnu"
export LD_LIBRARY_PATH="$PICTRIX_LIBRAW_LIB_DIR${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
```

`PICTRIX_LIBRAW_LINK_LIB`, `PICTRIX_LIBRAW_LINK_KIND`, and
`PICTRIX_LIBRAW_CXX_LIB` can override the inferred library name, linkage, and
C++ runtime. Without a staged root, the build script discovers LibRaw through
`pkg-config`.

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
