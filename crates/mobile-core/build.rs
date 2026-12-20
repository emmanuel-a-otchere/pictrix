use std::env;
use std::path::{Path, PathBuf};

fn main() {
    for variable in [
        "PICTRIX_LIBRAW_ROOT",
        "PICTRIX_LIBRAW_LIB_DIR",
        "PICTRIX_LIBRAW_LINK_LIB",
        "PICTRIX_LIBRAW_LINK_KIND",
        "PICTRIX_LIBRAW_CXX_LIB",
        "PKG_CONFIG_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    println!("cargo:rerun-if-changed=native/libraw_shim.c");
    println!("cargo:rerun-if-changed=native/libraw_shim.h");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let native = if let Some(root) = env::var_os("PICTRIX_LIBRAW_ROOT") {
        staged(PathBuf::from(root), &target_os)
    } else {
        system()
    };

    let mut shim = cc::Build::new();
    shim.file("native/libraw_shim.c");
    for path in &native.include_paths {
        shim.include(path);
    }
    shim.flag_if_supported("-std=c99");
    shim.compile("pictrix_libraw_shim");

    for path in &native.link_paths {
        println!("cargo:rustc-link-search=native={}", path.display());
    }
    for path in &native.framework_paths {
        println!("cargo:rustc-link-search=framework={}", path.display());
    }
    for (kind, library) in &native.libraries {
        println!("cargo:rustc-link-lib={kind}={library}");
    }
    for framework in &native.frameworks {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}

struct NativeLibrary {
    include_paths: Vec<PathBuf>,
    link_paths: Vec<PathBuf>,
    framework_paths: Vec<PathBuf>,
    libraries: Vec<(String, String)>,
    frameworks: Vec<String>,
}

fn staged(root: PathBuf, target_os: &str) -> NativeLibrary {
    let include = root.join("include");
    let header_exists =
        include.join("libraw/libraw.h").exists() || include.join("libraw.h").exists();
    if !header_exists {
        panic!(
            "PICTRIX_LIBRAW_ROOT {} does not contain include/libraw/libraw.h or include/libraw.h",
            root.display()
        );
    }
    let lib_dir = env::var_os("PICTRIX_LIBRAW_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("lib"));
    if !lib_dir.is_dir() {
        panic!(
            "LibRaw library directory {} does not exist",
            lib_dir.display()
        );
    }
    let name = env::var("PICTRIX_LIBRAW_LINK_LIB").unwrap_or_else(|_| {
        if lib_dir.join("libraw_r.a").exists() || lib_dir.join("raw_r.lib").exists() {
            "raw_r".to_string()
        } else {
            "raw".to_string()
        }
    });
    let kind = env::var("PICTRIX_LIBRAW_LINK_KIND").unwrap_or_else(|_| {
        if library_exists(&lib_dir, &name, true) {
            "dylib".to_string()
        } else {
            "static".to_string()
        }
    });
    if !library_exists(&lib_dir, &name, kind == "dylib") {
        panic!(
            "LibRaw {kind} library {name} was not found in {}",
            lib_dir.display()
        );
    }
    let mut libraries = vec![(kind, name)];
    if let Some(cxx) = env::var_os("PICTRIX_LIBRAW_CXX_LIB") {
        libraries.push(("dylib".to_string(), cxx.to_string_lossy().into_owned()));
    } else if let Some(cxx) = default_cxx_library(target_os) {
        libraries.push(("dylib".to_string(), cxx.to_string()));
    }
    NativeLibrary {
        include_paths: vec![include],
        link_paths: vec![lib_dir],
        framework_paths: Vec::new(),
        libraries,
        frameworks: Vec::new(),
    }
}

fn system() -> NativeLibrary {
    let library = pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("libraw")
        .or_else(|_| pkg_config::Config::new().cargo_metadata(false).probe("libraw_r"))
        .unwrap_or_else(|error| {
            panic!(
                "LibRaw was not found through pkg-config: {error}. Install LibRaw development files or set PICTRIX_LIBRAW_ROOT."
            )
        });
    NativeLibrary {
        include_paths: library.include_paths,
        link_paths: library.link_paths,
        framework_paths: library.framework_paths,
        libraries: library
            .libs
            .into_iter()
            .map(|library| ("dylib".to_string(), library))
            .collect(),
        frameworks: library.frameworks,
    }
}

fn library_exists(directory: &Path, name: &str, dynamic: bool) -> bool {
    if dynamic {
        ["so", "dylib", "dll"]
            .iter()
            .any(|extension| directory.join(format!("lib{name}.{extension}")).exists())
            || directory.join(format!("{name}.dll")).exists()
    } else {
        directory.join(format!("lib{name}.a")).exists()
            || directory.join(format!("{name}.lib")).exists()
    }
}

fn default_cxx_library(target_os: &str) -> Option<&'static str> {
    match target_os {
        "macos" | "ios" => Some("c++"),
        "android" => Some("c++_shared"),
        "windows" => None,
        _ => Some("stdc++"),
    }
}
