use anyhow::{bail, Result};
use std::env;

mod arch;

fn main() -> Result<()> {
    let task = env::args().nth(1);
    match task.as_deref() {
        Some("arch-check") => arch::check(),
        Some("validate-tokens") => validate_tokens(),
        Some("help") | None => {
            print_help();
            Ok(())
        }
        Some(other) => {
            bail!("Unknown task: {other}. Run `cargo xtask help` for usage.")
        }
    }
}

fn print_help() {
    println!("Pictrix xtask");
    println!();
    println!("Usage: cargo xtask <task>");
    println!();
    println!("Tasks:");
    println!("  arch-check       Verify crate dependency boundaries");
    println!("  validate-tokens  Validate design token JSON files");
    println!("  help             Show this help message");
}

fn validate_tokens() -> Result<()> {
    println!("Validating design token JSON files...");

    let tokens_dir = std::path::Path::new("crates/design-tokens/tokens");

    for entry in std::fs::read_dir(tokens_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let content = std::fs::read_to_string(&path)?;
            let _: serde_json::Value = serde_json::from_str(&content)
                .map_err(|e| anyhow::anyhow!("Invalid JSON in {}: {}", path.display(), e))?;
            println!("  ✓ {}", path.display());
        }
    }

    println!("\nAll token files are valid.");
    Ok(())
}
