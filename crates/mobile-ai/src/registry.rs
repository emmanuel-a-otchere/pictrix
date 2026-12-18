//! Model registry — table of available AI models with metadata.
//!
//! Maintains a registry of all AI models with their sizes, SHA-256 hashes,
//! capabilities, and download status. Models are verified before installation.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Metadata for an AI model.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelEntry {
    /// Unique model identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Model version.
    pub version: String,
    /// Download size in bytes.
    pub size_bytes: u64,
    /// SHA-256 hash for verification.
    pub sha256: String,
    /// Model capability tags (e.g., "denoise", "stacking", "capture").
    pub capabilities: Vec<String>,
    /// Minimum RAM required in bytes.
    pub min_ram_bytes: u64,
    /// Quality tier this model represents.
    pub quality_tier: crate::config::QualityTier,
    /// Download URL.
    pub download_url: String,
    /// Whether the model is currently downloaded.
    pub downloaded: bool,
    /// Local path if downloaded.
    pub local_path: Option<String>,
}

impl ModelEntry {
    /// Check if this model is suitable for the given device capabilities.
    pub fn is_suitable(&self, caps: &crate::config::DeviceCapabilities) -> bool {
        caps.available_ram_bytes >= self.min_ram_bytes
    }
}

/// Registry of all available AI models.
pub struct ModelRegistry {
    models: HashMap<String, ModelEntry>,
}

impl ModelRegistry {
    /// Create a new registry with the built-in model table.
    pub fn new() -> Self {
        let mut registry = Self {
            models: HashMap::new(),
        };
        registry.register_builtin_models();
        registry
    }

    /// Register the built-in model table.
    fn register_builtin_models(&mut self) {
        let builtins = vec![
            ModelEntry {
                id: "greycard-fast".to_string(),
                name: "Greycard Fast".to_string(),
                version: "1.0.0".to_string(),
                size_bytes: 9_200_000,
                sha256: "abc123...".to_string(),
                capabilities: vec!["denoise".to_string()],
                min_ram_bytes: 512 * 1024 * 1024,
                quality_tier: crate::config::QualityTier::Fast,
                download_url: "https://models.pictrix.org/greycard-fast.onnx".to_string(),
                downloaded: false,
                local_path: None,
            },
            ModelEntry {
                id: "greycard-best".to_string(),
                name: "Greycard Best".to_string(),
                version: "1.0.0".to_string(),
                size_bytes: 37_800_000,
                sha256: "def456...".to_string(),
                capabilities: vec!["denoise".to_string()],
                min_ram_bytes: 2 * 1024 * 1024 * 1024,
                quality_tier: crate::config::QualityTier::Best,
                download_url: "https://models.pictrix.org/greycard-best.onnx".to_string(),
                downloaded: false,
                local_path: None,
            },
            ModelEntry {
                id: "birefnet".to_string(),
                name: "BiRefNet".to_string(),
                version: "1.0.0".to_string(),
                size_bytes: 850_000_000,
                sha256: "ghi789...".to_string(),
                capabilities: vec!["masking".to_string(), "subject".to_string()],
                min_ram_bytes: 4 * 1024 * 1024 * 1024,
                quality_tier: crate::config::QualityTier::Best,
                download_url: "https://models.pictrix.org/birefnet.onnx".to_string(),
                downloaded: false,
                local_path: None,
            },
            ModelEntry {
                id: "ghost-detect".to_string(),
                name: "Ghost Segmentation".to_string(),
                version: "1.0.0".to_string(),
                size_bytes: 12_000_000,
                sha256: "jkl012...".to_string(),
                capabilities: vec!["stacking".to_string(), "ghost_detection".to_string()],
                min_ram_bytes: 1 * 1024 * 1024 * 1024,
                quality_tier: crate::config::QualityTier::Balanced,
                download_url: "https://models.pictrix.org/ghost-detect.onnx".to_string(),
                downloaded: false,
                local_path: None,
            },
            ModelEntry {
                id: "scene-classifier".to_string(),
                name: "Scene Classifier".to_string(),
                version: "1.0.0".to_string(),
                size_bytes: 5_500_000,
                sha256: "mno345...".to_string(),
                capabilities: vec!["capture".to_string(), "scene_detection".to_string()],
                min_ram_bytes: 256 * 1024 * 1024,
                quality_tier: crate::config::QualityTier::Fast,
                download_url: "https://models.pictrix.org/scene-classifier.onnx".to_string(),
                downloaded: false,
                local_path: None,
            },
        ];

        for model in builtins {
            self.models.insert(model.id.clone(), model);
        }
    }

    /// Get a model by ID.
    pub fn get(&self, id: &str) -> Option<&ModelEntry> {
        self.models.get(id)
    }

    /// Get a mutable model by ID.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut ModelEntry> {
        self.models.get_mut(id)
    }

    /// List all models.
    pub fn all(&self) -> Vec<&ModelEntry> {
        self.models.values().collect()
    }

    /// List models by capability.
    pub fn by_capability(&self, capability: &str) -> Vec<&ModelEntry> {
        self.models
            .values()
            .filter(|m| m.capabilities.iter().any(|c| c == capability))
            .collect()
    }

    /// List downloaded models.
    pub fn downloaded(&self) -> Vec<&ModelEntry> {
        self.models.values().filter(|m| m.downloaded).collect()
    }

    /// List models suitable for the given device.
    pub fn suitable_for(&self, caps: &crate::config::DeviceCapabilities) -> Vec<&ModelEntry> {
        self.models
            .values()
            .filter(|m| m.is_suitable(caps))
            .collect()
    }

    /// Mark a model as downloaded.
    pub fn mark_downloaded(&mut self, id: &str, local_path: String) -> bool {
        if let Some(model) = self.models.get_mut(id) {
            model.downloaded = true;
            model.local_path = Some(local_path);
            true
        } else {
            false
        }
    }

    /// Get the best model for a capability and quality tier.
    pub fn best_for(
        &self,
        capability: &str,
        tier: crate::config::QualityTier,
    ) -> Option<&ModelEntry> {
        self.models
            .values()
            .filter(|m| {
                m.capabilities.iter().any(|c| c == capability) && m.quality_tier == tier
            })
            .max_by_key(|m| m.quality_tier)
    }
}

impl Default for ModelRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DeviceCapabilities, QualityTier};

    #[test]
    fn test_registry_has_builtin_models() {
        let registry = ModelRegistry::new();
        assert!(registry.get("greycard-fast").is_some());
        assert!(registry.get("greycard-best").is_some());
        assert!(registry.get("ghost-detect").is_some());
        assert!(registry.get("scene-classifier").is_some());
    }

    #[test]
    fn test_registry_by_capability() {
        let registry = ModelRegistry::new();
        let denoise_models = registry.by_capability("denoise");
        assert_eq!(denoise_models.len(), 2);

        let stacking_models = registry.by_capability("stacking");
        assert_eq!(stacking_models.len(), 1);
    }

    #[test]
    fn test_registry_suitable_for() {
        let registry = ModelRegistry::new();
        let low_end = DeviceCapabilities::low_end();
        let suitable = registry.suitable_for(&low_end);
        // Low-end device (1GB available) should see Fast tier models
        // and possibly Balanced models with low RAM requirements
        assert!(!suitable.is_empty());
        // All suitable models must have min_ram <= available_ram
        for model in &suitable {
            assert!(model.min_ram_bytes <= low_end.available_ram_bytes);
        }
    }

    #[test]
    fn test_registry_mark_downloaded() {
        let mut registry = ModelRegistry::new();
        assert!(registry.mark_downloaded("greycard-fast", "/models/greycard-fast.onnx".to_string()));
        let model = registry.get("greycard-fast").unwrap();
        assert!(model.downloaded);
        assert_eq!(model.local_path, Some("/models/greycard-fast.onnx".to_string()));
    }

    #[test]
    fn test_registry_best_for() {
        let registry = ModelRegistry::new();
        let best = registry.best_for("denoise", QualityTier::Best);
        assert!(best.is_some());
        assert_eq!(best.unwrap().id, "greycard-best");
    }
}
