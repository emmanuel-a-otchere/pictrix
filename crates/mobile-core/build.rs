use std::env;
use std::path::{Path, PathBuf};

fn main() {
    for variable in [
        "PICTRIX_LIBRAW_ROOT",
        "PICTRIX_LIBRAW_LIB_DIR",
        "PICTRIX_LIBRAW_LINK_LIB",
        "PICTRIX_LIBRAW_LINK_KIND",
        "PICTRIX_LIBRAW_CXX_LIB",
        "PICTRIX_LENSFUN_ROOT",
        "PICTRIX_LENSFUN_LIB_DIR",
        "PICTRIX_LENSFUN_LINK_LIB",
        "PICTRIX_LENSFUN_LINK_KIND",
        "PICTRIX_LENSFUN_CXX_LIB",
        "PKG_CONFIG_PATH",
    ] {
        println!("cargo:rerun-if-env-changed={variable}");
    }
    for source in [
        "native/libraw_shim.c",
        "native/libraw_shim.h",
        "native/lensfun_shim.c",
        "native/lensfun_shim.h",
    ] {
        println!("cargo:rerun-if-changed={source}");
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let libraw = if let Some(root) = env::var_os("PICTRIX_LIBRAW_ROOT") {
        staged_libraw(PathBuf::from(root), &target_os)
    } else {
        system_libraw()
    };
    let lensfun = if let Some(root) = env::var_os("PICTRIX_LENSFUN_ROOT") {
        staged_lensfun(PathBuf::from(root), &target_os)
    } else {
        system_lensfun()
    };

    compile_shim("native/libraw_shim.c", "pictrix_libraw_shim", &libraw);
    compile_shim("native/lensfun_shim.c", "pictrix_lensfun_shim", &lensfun);
    emit_link_metadata(&libraw);
    emit_link_metadata(&lensfun);
}

fn compile_shim(source: &str, library: &str, native: &NativeLibrary) {
    let mut shim = cc::Build::new();
    shim.file(source);
    for path in &native.include_paths {
        shim.include(path);
    }
    shim.flag_if_supported("-std=c99");
    shim.compile(library);
}

fn emit_link_metadata(native: &NativeLibrary) {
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

fn staged_libraw(root: PathBuf, target_os: &str) -> NativeLibrary {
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
    NativeLibrary {
        include_paths: vec![include],
        link_paths: vec![lib_dir],
        framework_paths: Vec::new(),
        libraries: staged_libraries("PICTRIX_LIBRAW_CXX_LIB", target_os, kind, name),
        frameworks: Vec::new(),
    }
}

fn staged_lensfun(root: PathBuf, target_os: &str) -> NativeLibrary {
    let include = root.join("include");
    let header_exists =
        include.join("lensfun/lensfun.h").exists() || include.join("lensfun.h").exists();
    if !header_exists {
        panic!(
            "PICTRIX_LENSFUN_ROOT {} does not contain include/lensfun/lensfun.h or include/lensfun.h",
            root.display()
        );
    }
    let lib_dir = env::var_os("PICTRIX_LENSFUN_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("lib"));
    if !lib_dir.is_dir() {
        panic!(
            "Lensfun library directory {} does not exist",
            lib_dir.display()
        );
    }
    let name = env::var("PICTRIX_LENSFUN_LINK_LIB").unwrap_or_else(|_| "lensfun".to_string());
    let kind = env::var("PICTRIX_LENSFUN_LINK_KIND").unwrap_or_else(|_| {
        if library_exists(&lib_dir, &name, true) {
            "dylib".to_string()
        } else {
            "static".to_string()
        }
    });
    if !library_exists(&lib_dir, &name, kind == "dylib") {
        panic!(
            "Lensfun {kind} library {name} was not found in {}",
            lib_dir.display()
        );
    }
    NativeLibrary {
        include_paths: vec![include],
        link_paths: vec![lib_dir],
        framework_paths: Vec::new(),
        libraries: staged_libraries("PICTRIX_LENSFUN_CXX_LIB", target_os, kind, name),
        frameworks: Vec::new(),
    }
}

fn staged_libraries(
    cxx_variable: &str,
    target_os: &str,
    kind: String,
    name: String,
) -> Vec<(String, String)> {
    let mut libraries = vec![(kind, name)];
    if let Some(cxx) = env::var_os(cxx_variable) {
        libraries.push(("dylib".to_string(), cxx.to_string_lossy().into_owned()));
    } else if let Some(cxx) = default_cxx_library(target_os) {
        libraries.push(("dylib".to_string(), cxx.to_string()));
    }
    libraries
}

fn system_libraw() -> NativeLibrary {
    let library = pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("libraw")
        .or_else(|_| pkg_config::Config::new().cargo_metadata(false).probe("libraw_r"))
        .unwrap_or_else(|error| {
            panic!(
                "LibRaw was not found through pkg-config: {error}. Install LibRaw development files or set PICTRIX_LIBRAW_ROOT."
            )
        });
    from_pkg_config(library)
}

fn system_lensfun() -> NativeLibrary {
    let library = pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("lensfun")
        .unwrap_or_else(|error| {
            panic!(
                "Lensfun was not found through pkg-config: {error}. Install Lensfun development files or set PICTRIX_LENSFUN_ROOT."
            )
        });
    from_pkg_config(library)
}

fn from_pkg_config(library: pkg_config::Library) -> NativeLibrary {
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
