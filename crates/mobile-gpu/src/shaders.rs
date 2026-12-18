//! WGSL shader registry and compilation.
//!
//! Manages shader sources, compilation, and caching.
//! Shaders are embedded at compile time via `include_str!`.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// A WGSL shader source with metadata.
#[derive(Clone, Debug)]
pub struct ShaderSource {
    /// Unique name identifier.
    pub name: &'static str,
    /// WGSL source code.
    pub source: &'static str,
    /// Entry point function name.
    pub entry_point: &'static str,
    /// Shader category for organization.
    pub category: ShaderCategory,
}

/// Shader category for organizational purposes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShaderCategory {
    /// Common utilities shared across shaders.
    Common,
    /// Basic image adjustments (exposure, WB, contrast).
    BasicAdjustments,
    /// Tone mapping and color grading.
    ToneMapping,
    /// Demosaicing (Bayer, X-Trans).
    Demosaic,
    /// Geometry transforms (crop, rotate, perspective).
    Geometry,
    /// Mask rendering and compositing.
    Masks,
    /// Noise reduction.
    Noise,
    /// HDR merge and deghosting.
    StackHdr,
    /// Focus stacking.
    StackFocus,
    /// Panorama stitching.
    StackPanorama,
    /// Burst super-resolution.
    StackBurst,
    /// Night mode stacking.
    StackNight,
    /// Capture aids (focus peaking, level, histogram).
    Capture,
    /// Output formatting and encoding.
    Output,
}

/// Registry of all available shaders.
pub struct ShaderRegistry {
    shaders: HashMap<&'static str, ShaderSource>,
    compiled_cache: Arc<RwLock<HashMap<&'static str, Arc<wgpu::ShaderModule>>>>,
}

impl ShaderRegistry {
    /// Create a registry with all built-in shaders.
    pub fn new() -> Self {
        let mut registry = Self {
            shaders: HashMap::new(),
            compiled_cache: Arc::new(RwLock::new(HashMap::new())),
        };
        registry.register_builtin_shaders();
        registry
    }

    /// Register a shader source.
    pub fn register(&mut self, shader: ShaderSource) {
        self.shaders.insert(shader.name, shader);
    }

    /// Get a shader source by name.
    pub fn get(&self, name: &str) -> Option<&ShaderSource> {
        self.shaders.get(name)
    }

    /// Get all shaders in a category.
    pub fn by_category(&self, category: ShaderCategory) -> Vec<&ShaderSource> {
        self.shaders
            .values()
            .filter(|s| s.category == category)
            .collect()
    }

    /// Compile a shader and cache the result.
    pub fn compile(
        &self,
        device: &wgpu::Device,
        name: &str,
    ) -> Result<Arc<wgpu::ShaderModule>, ShaderError> {
        // Check cache first
        {
            let cache = self.compiled_cache.read().unwrap();
            if let Some(module) = cache.get(name) {
                return Ok(module.clone());
            }
        }

        let source = self
            .shaders
            .get(name)
            .ok_or_else(|| ShaderError::NotFound(name.to_string()))?;

        let module = Arc::new(device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(source.source.into()),
        }));

        // Cache the compiled module
        {
            let mut cache = self.compiled_cache.write().unwrap();
            cache.insert(
                self.shaders.get_key_value(name).unwrap().0,
                module.clone(),
            );
        }

        Ok(module)
    }

    /// Get the number of registered shaders.
    pub fn len(&self) -> usize {
        self.shaders.len()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.shaders.is_empty()
    }

    fn register_builtin_shaders(&mut self) {
        // Common utilities
        self.register(ShaderSource {
            name: "common",
            source: include_str!("shaders/common.wgsl"),
            entry_point: "",
            category: ShaderCategory::Common,
        });

        // Basic adjustments
        self.register(ShaderSource {
            name: "basic_adjustments",
            source: include_str!("shaders/basic_adjustments.wgsl"),
            entry_point: "apply_basic_adjustments",
            category: ShaderCategory::BasicAdjustments,
        });

        // Tone mapping
        self.register(ShaderSource {
            name: "tonemap",
            source: include_str!("shaders/tonemap.wgsl"),
            entry_point: "apply_tonemap",
            category: ShaderCategory::ToneMapping,
        });

        // Stacking shaders
        self.register(ShaderSource {
            name: "hdr_merge",
            source: include_str!("shaders/stack/hdr_merge.wgsl"),
            entry_point: "merge_hdr",
            category: ShaderCategory::StackHdr,
        });

        self.register(ShaderSource {
            name: "focus_blend",
            source: include_str!("shaders/stack/focus_blend.wgsl"),
            entry_point: "blend_focus",
            category: ShaderCategory::StackFocus,
        });

        self.register(ShaderSource {
            name: "pano_blend",
            source: include_str!("shaders/stack/pano_blend.wgsl"),
            entry_point: "blend_panorama",
            category: ShaderCategory::StackPanorama,
        });

        self.register(ShaderSource {
            name: "burst_superres",
            source: include_str!("shaders/stack/burst_superres.wgsl"),
            entry_point: "superres_burst",
            category: ShaderCategory::StackBurst,
        });

        self.register(ShaderSource {
            name: "night_stack",
            source: include_str!("shaders/stack/night_stack.wgsl"),
            entry_point: "stack_night",
            category: ShaderCategory::StackNight,
        });

        // Capture aids
        self.register(ShaderSource {
            name: "focus_peaking",
            source: include_str!("shaders/capture/focus_peaking.wgsl"),
            entry_point: "detect_edges",
            category: ShaderCategory::Capture,
        });

        self.register(ShaderSource {
            name: "histogram",
            source: include_str!("shaders/capture/histogram.wgsl"),
            entry_point: "compute_histogram",
            category: ShaderCategory::Capture,
        });
    }
}

impl Default for ShaderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Shader-related errors.
#[derive(Debug, thiserror::Error)]
pub enum ShaderError {
    #[error("Shader not found: {0}")]
    NotFound(String),

    #[error("Shader compilation failed: {0}")]
    CompilationFailed(String),

    #[error("Invalid entry point: {0}")]
    InvalidEntryPoint(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_not_empty() {
        let registry = ShaderRegistry::new();
        assert!(!registry.is_empty());
        assert!(registry.len() >= 10);
    }

    #[test]
    fn test_registry_get_shader() {
        let registry = ShaderRegistry::new();
        assert!(registry.get("common").is_some());
        assert!(registry.get("basic_adjustments").is_some());
        assert!(registry.get("hdr_merge").is_some());
        assert!(registry.get("nonexistent").is_none());
    }

    #[test]
    fn test_registry_by_category() {
        let registry = ShaderRegistry::new();
        let stack_shaders = registry.by_category(ShaderCategory::StackHdr);
        assert!(!stack_shaders.is_empty());

        let capture_shaders = registry.by_category(ShaderCategory::Capture);
        assert!(!capture_shaders.is_empty());
    }

    #[test]
    fn test_shader_source_fields() {
        let registry = ShaderRegistry::new();
        let shader = registry.get("hdr_merge").unwrap();
        assert_eq!(shader.name, "hdr_merge");
        assert_eq!(shader.entry_point, "merge_hdr");
        assert_eq!(shader.category, ShaderCategory::StackHdr);
        assert!(!shader.source.is_empty());
    }
}
