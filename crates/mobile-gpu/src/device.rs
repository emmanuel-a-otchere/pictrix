//! Headless wgpu device management for mobile platforms.
//!
//! Ported (simplified) from CalibRaw's `device.rs`.
//! Provides device creation optimized for Android (Vulkan) and iOS (Metal).

use std::fmt;

/// Default device limits for mobile GPU processing.
///
/// Mobile GPUs have tighter limits than desktop. These defaults are
/// conservative to work across a wide range of devices.
pub fn base_device_limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
    let adapter_limits = adapter.limits();
    let mut limits = wgpu::Limits::default();

    // Clamp to what the adapter actually supports
    limits.max_texture_dimension_2d = limits
        .max_texture_dimension_2d
        .min(adapter_limits.max_texture_dimension_2d);
    limits.max_storage_buffer_binding_size = limits
        .max_storage_buffer_binding_size
        .min(adapter_limits.max_storage_buffer_binding_size);
    limits.max_buffer_size = limits
        .max_buffer_size
        .min(adapter_limits.max_buffer_size);
    limits.max_compute_workgroup_size_x = limits
        .max_compute_workgroup_size_x
        .min(adapter_limits.max_compute_workgroup_size_x);
    limits.max_compute_workgroup_size_y = limits
        .max_compute_workgroup_size_y
        .min(adapter_limits.max_compute_workgroup_size_y);
    limits.max_compute_workgroups_per_dimension = limits
        .max_compute_workgroups_per_dimension
        .min(adapter_limits.max_compute_workgroups_per_dimension);

    // Mobile-specific: clamp inter-stage components for Metal on iOS
    limits.max_inter_stage_shader_components = limits
        .max_inter_stage_shader_components
        .min(adapter_limits.max_inter_stage_shader_components);

    limits
}

/// Backends to use for GPU processing.
///
/// Android: Vulkan (primary), GL (fallback for older devices)
/// iOS: Metal (primary)
/// Desktop testing: Vulkan/Metal/DX12, never GL (GL has context lock issues)
pub fn processing_backends() -> wgpu::Backends {
    wgpu::Backends::from_env().unwrap_or_else(|| {
        #[cfg(target_os = "android")]
        {
            wgpu::Backends::VULKAN | wgpu::Backends::GL
        }
        #[cfg(target_os = "ios")]
        {
            wgpu::Backends::METAL
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            wgpu::Backends::PRIMARY - wgpu::Backends::GL
        }
    })
}

/// Adapter selection preference.
#[derive(Clone, Copy, Debug)]
pub enum AdapterPreference {
    /// High performance (discrete GPU on desktop, default on mobile).
    HighPerformance,
    /// Low power (integrated GPU, battery saving on mobile).
    LowPower,
    /// Software fallback (CPU-based rendering, e.g., lavapipe/SwiftShader).
    Software,
}

impl From<AdapterPreference> for wgpu::PowerPreference {
    fn from(pref: AdapterPreference) -> Self {
        match pref {
            AdapterPreference::HighPerformance => wgpu::PowerPreference::HighPerformance,
            AdapterPreference::LowPower => wgpu::PowerPreference::LowPower,
            AdapterPreference::Software => wgpu::PowerPreference::None,
        }
    }
}

/// Request parameters for creating a GPU device.
#[derive(Clone, Debug)]
pub struct GpuDeviceRequest {
    /// Debug label for the device.
    pub label: String,
    /// Adapter selection preference.
    pub preference: AdapterPreference,
    /// Minimum 2D texture dimension required.
    pub min_texture_dimension: u32,
    /// Minimum storage buffer binding size (bytes).
    pub min_storage_buffer_size: u64,
}

impl Default for GpuDeviceRequest {
    fn default() -> Self {
        Self {
            label: "pictrix-mobile".to_string(),
            preference: AdapterPreference::HighPerformance,
            min_texture_dimension: 4096,
            min_storage_buffer_size: 128 * 1024 * 1024, // 128 MB
        }
    }
}

impl GpuDeviceRequest {
    /// Create a request optimized for photo preview (smaller textures).
    pub fn for_preview() -> Self {
        Self {
            label: "pictrix-preview".to_string(),
            preference: AdapterPreference::LowPower,
            min_texture_dimension: 2048,
            min_storage_buffer_size: 32 * 1024 * 1024, // 32 MB
        }
    }

    /// Create a request optimized for full-resolution export.
    pub fn for_export(max_dimension: u32) -> Self {
        Self {
            label: "pictrix-export".to_string(),
            preference: AdapterPreference::HighPerformance,
            min_texture_dimension: max_dimension,
            min_storage_buffer_size: 512 * 1024 * 1024, // 512 MB
        }
    }
}

/// A initialized GPU device with its queue and adapter info.
pub struct GpuDevice {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
    pub limits: wgpu::Limits,
}

impl GpuDevice {
    /// Get the backend used by this device.
    pub fn backend(&self) -> wgpu::Backend {
        self.adapter_info.backend
    }

    /// Check if this device is running on a software adapter.
    pub fn is_software(&self) -> bool {
        self.adapter_info.device_type == wgpu::DeviceType::Cpu
    }

    /// Get a human-readable device description.
    pub fn description(&self) -> String {
        format!(
            "{} ({:?})",
            self.adapter_info.name, self.adapter_info.backend
        )
    }
}

impl fmt::Debug for GpuDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GpuDevice")
            .field("adapter", &self.adapter_info.name)
            .field("backend", &self.adapter_info.backend)
            .finish()
    }
}

/// Errors from GPU device creation.
#[derive(Debug, thiserror::Error)]
pub enum GpuDeviceError {
    #[error("No suitable GPU adapter found: {0}")]
    NoAdapter(String),

    #[error("Adapter texture dimension too small: need {required}, have {supported} on {adapter}")]
    TextureTooLarge {
        required: u32,
        supported: u32,
        adapter: String,
    },

    #[error("Adapter storage buffer too small: need {required}, have {supported}")]
    StorageBufferTooSmall { required: u64, supported: u64 },

    #[error("Device creation failed: {0}")]
    DeviceCreation(String),
}

/// Request a headless GPU device (no window/surface required).
///
/// This is the primary entry point for GPU initialization on mobile.
/// Uses `pollster` for async-to-sync bridging since mobile app lifecycle
/// is synchronous from Rust's perspective.
pub fn request_device(request: &GpuDeviceRequest) -> Result<GpuDevice, GpuDeviceError> {
    pollster::block_on(request_device_async(request))
}

/// Async variant of [`request_device`].
pub async fn request_device_async(
    request: &GpuDeviceRequest,
) -> Result<GpuDevice, GpuDeviceError> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: processing_backends(),
        ..Default::default()
    });

    let power_pref: wgpu::PowerPreference = request.preference.into();

    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: power_pref,
            force_fallback_adapter: matches!(request.preference, AdapterPreference::Software),
            compatible_surface: None,
        })
        .await
        .ok_or_else(|| GpuDeviceError::NoAdapter("No adapter found".to_string()))?;

    let adapter_info = adapter.get_info();
    let adapter_limits = adapter.limits();

    // Validate texture dimension
    if adapter_limits.max_texture_dimension_2d < request.min_texture_dimension {
        return Err(GpuDeviceError::TextureTooLarge {
            required: request.min_texture_dimension,
            supported: adapter_limits.max_texture_dimension_2d,
            adapter: adapter_info.name.clone(),
        });
    }

    // Validate storage buffer size
    if adapter_limits.max_storage_buffer_binding_size < request.min_storage_buffer_size as u32 {
        return Err(GpuDeviceError::StorageBufferTooSmall {
            required: request.min_storage_buffer_size,
            supported: adapter_limits.max_storage_buffer_binding_size as u64,
        });
    }

    let limits = base_device_limits(&adapter);

    let (device, queue) = adapter
        .request_device(
            &wgpu::DeviceDescriptor {
                label: Some(&request.label),
                required_features: wgpu::Features::empty(),
                required_limits: limits.clone(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None, // trace_path
        )
        .await
        .map_err(|e| GpuDeviceError::DeviceCreation(e.to_string()))?;

    Ok(GpuDevice {
        device,
        queue,
        adapter_info,
        limits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_request_default() {
        let req = GpuDeviceRequest::default();
        assert_eq!(req.min_texture_dimension, 4096);
        assert!(matches!(req.preference, AdapterPreference::HighPerformance));
    }

    #[test]
    fn test_device_request_for_preview() {
        let req = GpuDeviceRequest::for_preview();
        assert_eq!(req.min_texture_dimension, 2048);
        assert!(matches!(req.preference, AdapterPreference::LowPower));
    }

    #[test]
    fn test_device_request_for_export() {
        let req = GpuDeviceRequest::for_export(8192);
        assert_eq!(req.min_texture_dimension, 8192);
        assert!(matches!(req.preference, AdapterPreference::HighPerformance));
    }

    #[test]
    fn test_adapter_preference_conversion() {
        let hp: wgpu::PowerPreference = AdapterPreference::HighPerformance.into();
        assert_eq!(hp, wgpu::PowerPreference::HighPerformance);

        let lp: wgpu::PowerPreference = AdapterPreference::LowPower.into();
        assert_eq!(lp, wgpu::PowerPreference::LowPower);
    }

    #[test]
    fn test_processing_backends_not_empty() {
        let backends = processing_backends();
        assert!(!backends.is_empty());
    }

    // Note: Actual device creation tests require a GPU and are integration tests.
    // They are excluded from unit tests to work in CI without GPU access.
}
