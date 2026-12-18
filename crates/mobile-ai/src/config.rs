//! AI configuration and device capability detection.

use serde::{Deserialize, Serialize};

/// Quality tier for AI models.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QualityTier {
    /// Fast inference, smaller model, lower quality.
    Fast,
    /// Balanced speed and quality.
    Balanced,
    /// Best quality, largest model, slowest inference.
    Best,
}

impl QualityTier {
    pub fn label(&self) -> &'static str {
        match self {
            QualityTier::Fast => "Fast",
            QualityTier::Balanced => "Balanced",
            QualityTier::Best => "Best",
        }
    }
}

impl Default for QualityTier {
    fn default() -> Self {
        QualityTier::Balanced
    }
}

/// Device hardware capabilities relevant for AI inference.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    /// Total RAM in bytes.
    pub total_ram_bytes: u64,
    /// Available RAM in bytes.
    pub available_ram_bytes: u64,
    /// GPU memory in bytes (0 if no GPU).
    pub gpu_memory_bytes: u64,
    /// Number of CPU cores.
    pub cpu_cores: u32,
    /// Whether GPU inference is supported.
    pub gpu_inference_supported: bool,
    /// GPU execution provider name ("nnapi", "coreml", "webgpu", "cpu").
    pub gpu_provider: String,
}

impl DeviceCapabilities {
    /// Detect device capabilities at runtime.
    ///
    /// On desktop/stub, returns reasonable defaults.
    /// On mobile, this would query the actual hardware.
    pub fn detect() -> Self {
        // In a real implementation, this would query:
        // - Android: ActivityManager.MemoryInfo, NNAPI feature flags
        // - iOS: NSProcessInfo.physicalMemory, CoreML model capabilities
        Self {
            total_ram_bytes: 8 * 1024 * 1024 * 1024, // 8 GB default
            available_ram_bytes: 4 * 1024 * 1024 * 1024, // 4 GB available
            gpu_memory_bytes: 2 * 1024 * 1024 * 1024, // 2 GB GPU
            cpu_cores: 8,
            gpu_inference_supported: true,
            gpu_provider: "cpu".to_string(),
        }
    }

    /// Create a low-end device profile for testing.
    pub fn low_end() -> Self {
        Self {
            total_ram_bytes: 3 * 1024 * 1024 * 1024,
            available_ram_bytes: 1 * 1024 * 1024 * 1024,
            gpu_memory_bytes: 0,
            cpu_cores: 4,
            gpu_inference_supported: false,
            gpu_provider: "cpu".to_string(),
        }
    }

    /// Create a high-end device profile for testing.
    pub fn high_end() -> Self {
        Self {
            total_ram_bytes: 16 * 1024 * 1024 * 1024,
            available_ram_bytes: 12 * 1024 * 1024 * 1024,
            gpu_memory_bytes: 8 * 1024 * 1024 * 1024,
            cpu_cores: 8,
            gpu_inference_supported: true,
            gpu_provider: "nnapi".to_string(),
        }
    }

    /// Check if a model of the given size can run on this device.
    pub fn can_run_model(&self, model_size_bytes: u64) -> bool {
        // Model needs ~2x its size in RAM for inference workspace
        let required = model_size_bytes * 2;
        required <= self.available_ram_bytes
    }

    /// Recommend a quality tier based on device capabilities.
    pub fn recommended_tier(&self) -> QualityTier {
        let available_gb = self.available_ram_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
        if available_gb >= 8.0 && self.gpu_inference_supported {
            QualityTier::Best
        } else if available_gb >= 4.0 {
            QualityTier::Balanced
        } else {
            QualityTier::Fast
        }
    }
}

impl Default for DeviceCapabilities {
    fn default() -> Self {
        Self::detect()
    }
}

/// AI engine configuration.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiConfig {
    /// Whether AI features are enabled.
    pub enabled: bool,
    /// Preferred quality tier.
    pub quality_tier: QualityTier,
    /// Whether to allow model downloads over cellular.
    pub allow_cellular_downloads: bool,
    /// Maximum model cache size in bytes.
    pub max_cache_bytes: u64,
    /// Whether to prefer GPU inference when available.
    pub prefer_gpu: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            quality_tier: QualityTier::Balanced,
            allow_cellular_downloads: false,
            max_cache_bytes: 500 * 1024 * 1024, // 500 MB
            prefer_gpu: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quality_tier_ordering() {
        assert!(QualityTier::Fast < QualityTier::Balanced);
        assert!(QualityTier::Balanced < QualityTier::Best);
    }

    #[test]
    fn test_device_capabilities_low_end() {
        let caps = DeviceCapabilities::low_end();
        assert!(!caps.gpu_inference_supported);
        assert_eq!(caps.recommended_tier(), QualityTier::Fast);
    }

    #[test]
    fn test_device_capabilities_high_end() {
        let caps = DeviceCapabilities::high_end();
        assert!(caps.gpu_inference_supported);
        assert_eq!(caps.recommended_tier(), QualityTier::Best);
    }

    #[test]
    fn test_can_run_model() {
        let caps = DeviceCapabilities::high_end();
        // 37.8 MB model should fit
        assert!(caps.can_run_model(37_800_000));
        // 10 GB model should not fit
        assert!(!caps.can_run_model(10 * 1024 * 1024 * 1024));
    }

    #[test]
    fn test_ai_config_default() {
        let config = AiConfig::default();
        assert!(config.enabled);
        assert!(!config.allow_cellular_downloads);
        assert!(config.prefer_gpu);
    }
}
