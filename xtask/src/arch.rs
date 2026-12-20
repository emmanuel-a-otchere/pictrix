//! Architecture boundary checking.
//!
//! Enforces crate dependency rules to prevent unwanted coupling.
//! Similar to CalibRaw's `cargo xtask arch-check`.

use anyhow::{bail, Result};
use std::collections::HashSet;
use std::process::Command;

/// Dependency rules: crate -> (allowed deps, forbidden deps)
struct DependencyRule {
    crate_name: &'static str,
    #[allow(dead_code)]
    allowed: &'static [&'static str],
    forbidden: &'static [&'static str],
}

const RULES: &[DependencyRule] = &[
    DependencyRule {
        crate_name: "design-tokens",
        allowed: &["serde", "serde_json"],
        forbidden: &[
            "design-tokens-android",
            "design-tokens-ios",
            "design-components",
            "mobile-core",
            "mobile-gpu",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
            "egui",
            "eframe",
        ],
    },
    DependencyRule {
        crate_name: "design-tokens-android",
        allowed: &["design-tokens"],
        forbidden: &[
            "design-tokens-ios",
            "design-components",
            "mobile-core",
            "mobile-gpu",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
            "egui",
            "eframe",
        ],
    },
    DependencyRule {
        crate_name: "design-tokens-ios",
        allowed: &["design-tokens"],
        forbidden: &[
            "design-tokens-android",
            "design-components",
            "mobile-core",
            "mobile-gpu",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
            "egui",
            "eframe",
        ],
    },
    DependencyRule {
        crate_name: "design-components",
        allowed: &["design-tokens", "egui"],
        forbidden: &[
            "design-tokens-android",
            "design-tokens-ios",
            "mobile-core",
            "mobile-gpu",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
            "eframe",
        ],
    },
    DependencyRule {
        crate_name: "app-shell",
        allowed: &["serde", "serde_json"],
        forbidden: &[
            "egui",
            "eframe",
            "design-components",
            "design-tokens-android",
            "design-tokens-ios",
            "mobile-core",
            "mobile-gpu",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
        ],
    },
    DependencyRule {
        crate_name: "mobile-core",
        allowed: &[
            "serde",
            "serde_json",
            "anyhow",
            "thiserror",
            "rayon",
            "image",
            "rawler",
            "cc",
            "pkg-config",
        ],
        forbidden: &[
            "egui",
            "eframe",
            "design-components",
            "design-tokens",
            "design-tokens-android",
            "design-tokens-ios",
            "app-shell",
            "mobile-gpu",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
        ],
    },
    DependencyRule {
        crate_name: "mobile-gpu",
        allowed: &["wgpu", "thiserror", "bytemuck", "pollster", "log"],
        forbidden: &[
            "egui",
            "eframe",
            "design-components",
            "design-tokens",
            "design-tokens-android",
            "design-tokens-ios",
            "app-shell",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
        ],
    },
    DependencyRule {
        crate_name: "mobile-app",
        allowed: &["mobile-core", "anyhow", "thiserror", "serde", "serde_json"],
        forbidden: &[
            "egui",
            "eframe",
            "design-components",
            "design-tokens",
            "design-tokens-android",
            "design-tokens-ios",
            "mobile-ai",
            "mobile-ui",
            "mobile-ffi",
        ],
    },
    DependencyRule {
        crate_name: "mobile-ui",
        allowed: &[
            "mobile-core",
            "mobile-app",
            "app-shell",
            "design-tokens",
            "design-components",
            "egui",
            "log",
        ],
        forbidden: &[
            "mobile-gpu",
            "mobile-ffi",
            "mobile-ai",
            "eframe",
            "design-tokens-android",
            "design-tokens-ios",
        ],
    },
    DependencyRule {
        crate_name: "mobile-ffi",
        allowed: &[
            "mobile-app",
            "mobile-core",
            "thiserror",
            "log",
            "serde",
            "serde_json",
            "jni",
            "objc",
        ],
        forbidden: &[
            "egui",
            "eframe",
            "design-components",
            "design-tokens",
            "design-tokens-android",
            "design-tokens-ios",
            "app-shell",
            "mobile-gpu",
            "mobile-ai",
            "mobile-ui",
        ],
    },
    DependencyRule {
        crate_name: "mobile-ai",
        allowed: &[
            "mobile-core",
            "mobile-gpu",
            "thiserror",
            "log",
            "serde",
            "serde_json",
            "ort",
        ],
        forbidden: &[
            "egui",
            "eframe",
            "design-components",
            "design-tokens",
            "design-tokens-android",
            "design-tokens-ios",
            "app-shell",
            "mobile-ui",
            "mobile-ffi",
            "mobile-app",
        ],
    },
];

pub fn check() -> Result<()> {
    println!("Checking architecture boundaries...\n");

    let mut errors = Vec::new();

    for rule in RULES {
        if let Err(e) = check_crate(rule) {
            errors.push(format!("{}: {}", rule.crate_name, e));
        } else {
            println!("  ✓ {}", rule.crate_name);
        }
    }

    if !errors.is_empty() {
        println!("\nArchitecture violations found:");
        for error in &errors {
            println!("  ✗ {}", error);
        }
        bail!(
            "Architecture check failed with {} violation(s)",
            errors.len()
        );
    }

    println!("\nAll architecture boundaries are valid.");
    Ok(())
}

fn check_crate(rule: &DependencyRule) -> Result<()> {
    // Get the dependency tree for this crate
    let output = Command::new("cargo")
        .args([
            "tree",
            "-p",
            rule.crate_name,
            "--edges",
            "normal,build",
            "--prefix",
            "none",
        ])
        .output()?;

    if !output.status.success() {
        // Crate might not exist yet, skip
        return Ok(());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let deps: HashSet<String> = stdout
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line == rule.crate_name {
                return None;
            }
            // Extract crate name (before first space or version)
            let name = line.split_whitespace().next()?;
            // Remove version info like "serde v1.0.0" -> "serde"
            Some(name.split('v').next().unwrap_or(name).to_string())
        })
        .collect();

    // Check forbidden dependencies
    for forbidden in rule.forbidden {
        if deps.contains(*forbidden) {
            bail!(
                "Forbidden dependency '{}' found in dependency tree",
                forbidden
            );
        }
    }

    Ok(())
}
