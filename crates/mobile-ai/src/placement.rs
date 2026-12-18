//! CPU/GPU placement and memory admission for AI inference.
//!
//! Determines whether a model should run on CPU or GPU based on device
//! capabilities, model size, and current memory pressure.

use crate::config::DeviceCapabilities;
use serde::{Deserialize, Serialize};

/// Execution provider for AI inference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionProvider {
    Cpu,
    Gpu(String), // Provider name: "nnapi", "coreml", "webgpu"
}

impl ExecutionProvider {
    pub fn name(&self) -> &str {
        match self {
            ExecutionProvider::Cpu => "cpu",
            ExecutionProvider::Gpu(name) => name,
        }
    }

    pub fn is_gpu(&self) -> bool {
        matches!(self, ExecutionProvider::Gpu(_))
    }
}

/// Placement decision for a model.
#[derive(Clone, Debug)]
pub struct PlacementDecision {
    /// Which execution provider to use.
    pub provider: ExecutionProvider,
    /// Estimated memory usage in bytes.
    pub estimated_memory_bytes: u64,
    /// Whether the model fits in available memory.
    pub fits_in_memory: bool,
    /// Reason for the decision.
    pub reason: String,
}

/// Determine the best execution provider and placement for a model.
pub fn decide_placement(
    caps: &DeviceCapabilities,
    model_size_bytes: u64,
    prefer_gpu: bool,
) -> PlacementDecision {
    let estimated_memory = model_size_bytes * 2; // Model + workspace
    let fits = estimated_memory <= caps.available_ram_bytes;

    if !fits {
        return PlacementDecision {
            provider: ExecutionProvider::Cpu,
            estimated_memory_bytes: estimated_memory,
            fits_in_memory: false,
            reason: format!(
                "Model requires {}MB but only {}MB available",
                estimated_memory / (1024 * 1024),
                caps.available_ram_bytes / (1024 * 1024)
            ),
        };
    }

    if prefer_gpu && caps.gpu_inference_supported && caps.gpu_memory_bytes >= estimated_memory {
        return PlacementDecision {
            provider: ExecutionProvider::Gpu(caps.gpu_provider.clone()),
            estimated_memory_bytes: estimated_memory,
            fits_in_memory: true,
            reason: format!("GPU inference via {}", caps.gpu_provider),
        };
    }

    PlacementDecision {
        provider: ExecutionProvider::Cpu,
        estimated_memory_bytes: estimated_memory,
        fits_in_memory: true,
        reason: if !prefer_gpu {
            "GPU disabled by user preference".to_string()
        } else if !caps.gpu_inference_supported {
            "GPU inference not supported on this device".to_string()
        } else {
            "Insufficient GPU memory, falling back to CPU".to_string()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cpu_fallback_when_no_gpu() {
        let caps = DeviceCapabilities::low_end();
        let decision = decide_placement(&caps, 10_000_000, true);
        assert!(!decision.provider.is_gpu());
        assert_eq!(decision.provider, ExecutionProvider::Cpu);
    }

    #[test]
    fn test_gpu_when_available() {
        let caps = DeviceCapabilities::high_end();
        let decision = decide_placement(&caps, 10_000_000, true);
        assert!(decision.provider.is_gpu());
        assert!(decision.fits_in_memory);
    }

    #[test]
    fn test_cpu_when_gpu_disabled() {
        let caps = DeviceCapabilities::high_end();
        let decision = decide_placement(&caps, 10_000_000, false);
        assert!(!decision.provider.is_gpu());
        assert!(decision.reason.contains("disabled"));
    }

    #[test]
    fn test_memory_admission_too_large() {
        let caps = DeviceCapabilities::low_end();
        let decision = decide_placement(&caps, 10 * 1024 * 1024 * 1024, true);
        assert!(!decision.fits_in_memory);
    }

    #[test]
    fn test_execution_provider_name() {
        assert_eq!(ExecutionProvider::Cpu.name(), "cpu");
        assert_eq!(
            ExecutionProvider::Gpu("nnapi".to_string()).name(),
            "nnapi"
        );
    }
}
