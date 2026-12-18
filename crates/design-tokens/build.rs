use serde::Deserialize;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct PrimitiveTokens {
    color: HashMap<String, ColorValue>,
    spacing: HashMap<String, f32>,
    radius: HashMap<String, f32>,
    #[serde(rename = "fontSize")]
    font_size: HashMap<String, f32>,
    #[serde(rename = "fontWeight")]
    font_weight: HashMap<String, u16>,
    duration: HashMap<String, f32>,
    opacity: HashMap<String, f32>,
    elevation: HashMap<String, f32>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ColorValue {
    Simple(String),
    Scale(HashMap<String, String>),
}

#[derive(Debug, Deserialize)]
struct SemanticTokens {
    surface: HashMap<String, TokenRef>,
    text: HashMap<String, TokenRef>,
    accent: HashMap<String, TokenRef>,
    border: HashMap<String, TokenRef>,
    feedback: HashMap<String, TokenRef>,
    interactive: HashMap<String, TokenRef>,
    photo: HashMap<String, TokenRef>,
    capture: HashMap<String, TokenRef>,
    stacking: HashMap<String, TokenRef>,
}

#[derive(Debug, Deserialize)]
struct TokenRef {
    light: String,
    dark: String,
}

#[derive(Debug, Deserialize)]
struct ThemesFile {
    themes: HashMap<String, ThemeDef>,
}

#[derive(Debug, Deserialize)]
struct ThemeDef {
    label: String,
    description: String,
    is_dark: bool,
    palette: HashMap<String, String>,
}

fn to_snake_case(s: &str) -> String {
    let mut result = String::new();
    for (i, c) in s.chars().enumerate() {
        if c == '-' {
            result.push('_');
        } else if c.is_uppercase() && i > 0 {
            result.push('_');
            result.extend(c.to_lowercase());
        } else {
            result.extend(c.to_lowercase());
        }
    }
    result
}

fn to_constant_name(s: &str) -> String {
    let snake = to_snake_case(s).to_uppercase();
    // Prefix with underscore if starts with a digit (invalid Rust identifier)
    if snake.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("_{}", snake)
    } else {
        snake
    }
}

fn hex_to_rgb(hex: &str) -> (u8, u8, u8) {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        (
            u8::from_str_radix(&hex[0..2], 16).unwrap_or(0),
            u8::from_str_radix(&hex[2..4], 16).unwrap_or(0),
            u8::from_str_radix(&hex[4..6], 16).unwrap_or(0),
        )
    } else {
        (0, 0, 0)
    }
}

fn resolve_color_ref(reference: &str, primitives: &PrimitiveTokens) -> String {
    if reference.starts_with("{color.") && reference.ends_with('}') {
        let path = &reference[1..reference.len() - 1];
        let parts: Vec<&str> = path.split('.').collect();
        if parts.len() >= 2 && parts[0] == "color" {
            let color_name = parts[1];
            if let Some(ColorValue::Scale(scale)) = primitives.color.get(color_name) {
                if parts.len() >= 3 {
                    let shade = parts[2];
                    if let Some(hex) = scale.get(shade) {
                        return hex.clone();
                    }
                }
            } else if let Some(ColorValue::Simple(hex)) = primitives.color.get(color_name) {
                return hex.clone();
            }
        }
    }
    reference.to_string()
}

fn resolve_palette_value(value: &str, primitives: &PrimitiveTokens) -> String {
    if value.starts_with("{color.") && value.ends_with('}') {
        let hex = resolve_color_ref(value, primitives);
        let (r, g, b) = hex_to_rgb(&hex);
        format!("ColorValue::Rgb({}, {}, {})", r, g, b)
    } else if value.starts_with("rgba(") {
        let inner = &value[5..value.len() - 1];
        let parts: Vec<&str> = inner.split(',').map(|s| s.trim()).collect();
        if parts.len() == 4 {
            let r = parts[0].parse::<u8>().unwrap_or(0);
            let g = parts[1].parse::<u8>().unwrap_or(0);
            let b = parts[2].parse::<u8>().unwrap_or(0);
            let a = parts[3].parse::<f32>().unwrap_or(1.0);
            format!("ColorValue::Rgba({}, {}, {}, {})", r, g, b, a)
        } else {
            "ColorValue::Rgb(0, 0, 0)".to_string()
        }
    } else if value.starts_with('#') {
        let (r, g, b) = hex_to_rgb(value);
        format!("ColorValue::Rgb({}, {}, {})", r, g, b)
    } else {
        "ColorValue::Rgb(0, 0, 0)".to_string()
    }
}

fn resolve_token_value(value: &str, primitives: &PrimitiveTokens) -> String {
    if value.starts_with("{color.") && value.ends_with('}') {
        let hex = resolve_color_ref(value, primitives);
        let (r, g, b) = hex_to_rgb(&hex);
        format!("ResolvedColor::Rgb({}, {}, {})", r, g, b)
    } else if value.starts_with("rgba(") {
        let inner = &value[5..value.len() - 1];
        let parts: Vec<&str> = inner.split(',').map(|s| s.trim()).collect();
        if parts.len() == 4 {
            let r = parts[0].parse::<u8>().unwrap_or(0);
            let g = parts[1].parse::<u8>().unwrap_or(0);
            let b = parts[2].parse::<u8>().unwrap_or(0);
            let a = parts[3].parse::<f32>().unwrap_or(1.0);
            format!("ResolvedColor::Rgba({}, {}, {}, {})", r, g, b, a)
        } else {
            "ResolvedColor::Rgb(0, 0, 0)".to_string()
        }
    } else if value.starts_with('#') {
        let (r, g, b) = hex_to_rgb(value);
        format!("ResolvedColor::Rgb({}, {}, {})", r, g, b)
    } else {
        "ResolvedColor::Rgb(0, 0, 0)".to_string()
    }
}

fn main() {
    let out_dir = env::var("OUT_DIR").unwrap();
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let tokens_dir = Path::new(&manifest_dir).join("tokens");

    println!(
        "cargo:rerun-if-changed={}",
        tokens_dir.join("primitive.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        tokens_dir.join("semantic.json").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        tokens_dir.join("themes.json").display()
    );

    let primitive_path = tokens_dir.join("primitive.json");
    let primitive_content =
        fs::read_to_string(&primitive_path).expect("Failed to read primitive.json");
    let primitives: PrimitiveTokens =
        serde_json::from_str(&primitive_content).expect("Failed to parse primitive.json");

    let semantic_path = tokens_dir.join("semantic.json");
    let semantic_content =
        fs::read_to_string(&semantic_path).expect("Failed to read semantic.json");
    let semantics: SemanticTokens =
        serde_json::from_str(&semantic_content).expect("Failed to parse semantic.json");

    let themes_path = tokens_dir.join("themes.json");
    let themes_content = fs::read_to_string(&themes_path).expect("Failed to read themes.json");
    let themes_file: ThemesFile =
        serde_json::from_str(&themes_content).expect("Failed to parse themes.json");

    generate_primitive_constants(&primitives, &out_dir);
    generate_semantic_constants(&semantics, &primitives, &out_dir);
    generate_theme_constants(&themes_file, &primitives, &out_dir);
}

fn format_f32(value: f32) -> String {
    if value == value.trunc() {
        format!("{:.1}", value)
    } else {
        format!("{}", value)
    }
}

fn generate_primitive_constants(primitives: &PrimitiveTokens, out_dir: &str) {
    let mut code = String::new();
    code.push_str("// Auto-generated from primitive.json. Do not edit manually.\n\n");

    // Colors
    code.push_str("/// Primitive color values as (r, g, b) tuples.\n");
    code.push_str("pub mod color {\n");

    let mut color_names: Vec<_> = primitives.color.keys().collect();
    color_names.sort();

    for name in color_names {
        let value = &primitives.color[name];
        let mod_name = to_snake_case(name);
        match value {
            ColorValue::Simple(hex) => {
                let (r, g, b) = hex_to_rgb(hex);
                code.push_str(&format!(
                    "    pub const {}: (u8, u8, u8) = ({}, {}, {});\n",
                    to_constant_name(name),
                    r,
                    g,
                    b
                ));
            }
            ColorValue::Scale(scale) => {
                code.push_str(&format!("    pub mod {} {{\n", mod_name));
                let mut shades: Vec<_> = scale.keys().collect();
                shades.sort();
                for shade in shades {
                    let hex = &scale[shade];
                    let (r, g, b) = hex_to_rgb(hex);
                    code.push_str(&format!(
                        "        pub const {}: (u8, u8, u8) = ({}, {}, {});\n",
                        to_constant_name(shade),
                        r,
                        g,
                        b
                    ));
                }
                code.push_str("    }\n");
            }
        }
    }
    code.push_str("}\n\n");

    // Spacing
    code.push_str("/// Spacing values in points.\n");
    code.push_str("pub mod spacing {\n");
    let mut spacing_names: Vec<_> = primitives.spacing.keys().collect();
    spacing_names.sort();
    for name in spacing_names {
        let value = &primitives.spacing[name];
        code.push_str(&format!(
            "    pub const {}: f32 = {};\n",
            to_constant_name(name),
            format_f32(*value)
        ));
    }
    code.push_str("}\n\n");

    // Radius
    code.push_str("/// Corner radius values in points.\n");
    code.push_str("pub mod radius {\n");
    let mut radius_names: Vec<_> = primitives.radius.keys().collect();
    radius_names.sort();
    for name in radius_names {
        let value = &primitives.radius[name];
        code.push_str(&format!(
            "    pub const {}: f32 = {};\n",
            to_constant_name(name),
            format_f32(*value)
        ));
    }
    code.push_str("}\n\n");

    // Font sizes
    code.push_str("/// Font size values in points.\n");
    code.push_str("pub mod font_size {\n");
    let mut fs_names: Vec<_> = primitives.font_size.keys().collect();
    fs_names.sort();
    for name in fs_names {
        let value = &primitives.font_size[name];
        code.push_str(&format!(
            "    pub const {}: f32 = {};\n",
            to_constant_name(name),
            format_f32(*value)
        ));
    }
    code.push_str("}\n\n");

    // Font weights
    code.push_str("/// Font weight values.\n");
    code.push_str("pub mod font_weight {\n");
    let mut fw_names: Vec<_> = primitives.font_weight.keys().collect();
    fw_names.sort();
    for name in fw_names {
        let value = &primitives.font_weight[name];
        code.push_str(&format!(
            "    pub const {}: u16 = {};\n",
            to_constant_name(name),
            value
        ));
    }
    code.push_str("}\n\n");

    // Duration
    code.push_str("/// Animation duration values in milliseconds.\n");
    code.push_str("pub mod duration {\n");
    let mut dur_names: Vec<_> = primitives.duration.keys().collect();
    dur_names.sort();
    for name in dur_names {
        let value = &primitives.duration[name];
        code.push_str(&format!(
            "    pub const {}: f32 = {};\n",
            to_constant_name(name),
            format_f32(*value)
        ));
    }
    code.push_str("}\n\n");

    // Opacity
    code.push_str("/// Opacity values (0.0 - 1.0).\n");
    code.push_str("pub mod opacity {\n");
    let mut op_names: Vec<_> = primitives.opacity.keys().collect();
    op_names.sort();
    for name in op_names {
        let value = &primitives.opacity[name];
        code.push_str(&format!(
            "    pub const {}: f32 = {};\n",
            to_constant_name(name),
            format_f32(*value)
        ));
    }
    code.push_str("}\n\n");

    // Elevation
    code.push_str("/// Elevation values in points.\n");
    code.push_str("pub mod elevation {\n");
    let mut el_names: Vec<_> = primitives.elevation.keys().collect();
    el_names.sort();
    for name in el_names {
        let value = &primitives.elevation[name];
        code.push_str(&format!(
            "    pub const {}: f32 = {};\n",
            to_constant_name(name),
            format_f32(*value)
        ));
    }
    code.push_str("}\n");

    let dest = Path::new(out_dir).join("primitive_tokens.rs");
    fs::write(&dest, code).expect("Failed to write primitive_tokens.rs");
}

fn generate_semantic_constants(
    semantics: &SemanticTokens,
    primitives: &PrimitiveTokens,
    out_dir: &str,
) {
    let mut code = String::new();
    code.push_str("// Auto-generated from semantic.json. Do not edit manually.\n\n");

    generate_semantic_group(&mut code, "surface", &semantics.surface, primitives);
    generate_semantic_group(&mut code, "text", &semantics.text, primitives);
    generate_semantic_group(&mut code, "accent", &semantics.accent, primitives);
    generate_semantic_group(&mut code, "border", &semantics.border, primitives);
    generate_semantic_group(&mut code, "feedback", &semantics.feedback, primitives);
    generate_semantic_group(&mut code, "interactive", &semantics.interactive, primitives);
    generate_semantic_group(&mut code, "photo", &semantics.photo, primitives);
    generate_semantic_group(&mut code, "capture", &semantics.capture, primitives);
    generate_semantic_group(&mut code, "stacking", &semantics.stacking, primitives);

    let dest = Path::new(out_dir).join("semantic_tokens.rs");
    fs::write(&dest, code).expect("Failed to write semantic_tokens.rs");
}

fn generate_semantic_group(
    code: &mut String,
    group_name: &str,
    tokens: &HashMap<String, TokenRef>,
    primitives: &PrimitiveTokens,
) {
    code.push_str(&format!("/// Semantic tokens for {}\n", group_name));
    code.push_str(&format!("pub mod {} {{\n", group_name));
    code.push_str("    use super::super::{ColorValue, ResolvedColor};\n\n");

    let mut names: Vec<_> = tokens.keys().collect();
    names.sort();

    for name in names {
        let token_ref = &tokens[name];
        let const_name = to_constant_name(name);
        let light_val = resolve_token_value(&token_ref.light, primitives);
        let dark_val = resolve_token_value(&token_ref.dark, primitives);

        code.push_str(&format!(
            "    pub const {}: ColorValue = ColorValue::Themed {{ light: {}, dark: {} }};\n",
            const_name, light_val, dark_val
        ));
    }
    code.push_str("}\n\n");
}

fn generate_theme_constants(themes_file: &ThemesFile, primitives: &PrimitiveTokens, out_dir: &str) {
    let mut code = String::new();
    code.push_str("// Auto-generated from themes.json. Do not edit manually.\n\n");

    let mut theme_ids: Vec<_> = themes_file.themes.keys().collect();
    theme_ids.sort();

    for id in &theme_ids {
        let theme = &themes_file.themes[*id];
        let const_name = to_constant_name(id);
        code.push_str(&format!(
            "pub const {}: ThemeDefinition = ThemeDefinition {{\n",
            const_name
        ));
        code.push_str(&format!("    id: \"{}\",\n", id));
        code.push_str(&format!("    label: \"{}\",\n", theme.label));
        code.push_str(&format!("    description: \"{}\",\n", theme.description));
        code.push_str(&format!("    is_dark: {},\n", theme.is_dark));
        code.push_str("    palette: Palette {\n");

        let palette_fields = [
            ("accent", "accent"),
            ("accent_bright", "accent_bright"),
            ("background", "background"),
            ("panel", "panel"),
            ("card", "card"),
            ("border", "border"),
            ("text_primary", "text_primary"),
            ("text_secondary", "text_secondary"),
        ];

        for (json_key, field_name) in palette_fields {
            if let Some(value) = theme.palette.get(json_key) {
                let resolved = resolve_palette_value(value, primitives);
                code.push_str(&format!("        {}: {},\n", field_name, resolved));
            } else {
                code.push_str(&format!(
                    "        {}: ColorValue::Rgb(0, 0, 0),\n",
                    field_name
                ));
            }
        }

        code.push_str("    },\n");
        code.push_str("};\n\n");
    }

    code.push_str("/// All themes in display order.\n");
    code.push_str("pub const ALL: &[ThemeDefinition] = &[\n");
    for id in &theme_ids {
        code.push_str(&format!("    {},\n", to_constant_name(id)));
    }
    code.push_str("];\n");

    let dest = Path::new(out_dir).join("theme_tokens.rs");
    fs::write(&dest, code).expect("Failed to write theme_tokens.rs");
}
