//! GPU compute pipeline management.
//!
//! Provides pipeline creation, caching, and dispatch for WGSL compute shaders.

use crate::shaders::{ShaderError, ShaderRegistry};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// A compiled compute pipeline ready for dispatch.
pub struct GpuPipeline {
    pipeline: wgpu::ComputePipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    entry_point: String,
}

impl GpuPipeline {
    /// Get the bind group layout for creating bind groups.
    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_group_layout
    }

    /// Get the underlying wgpu pipeline.
    pub fn pipeline(&self) -> &wgpu::ComputePipeline {
        &self.pipeline
    }

    /// Get the entry point name.
    pub fn entry_point(&self) -> &str {
        &self.entry_point
    }
}

/// Cache of compiled compute pipelines.
///
/// Pipelines are expensive to create; this cache avoids recompilation
/// when the same shader is used across frames.
pub struct PipelineCache {
    device: Arc<wgpu::Device>,
    shader_registry: Arc<ShaderRegistry>,
    pipelines: RwLock<HashMap<String, Arc<GpuPipeline>>>,
}

impl PipelineCache {
    pub fn new(device: Arc<wgpu::Device>, shader_registry: Arc<ShaderRegistry>) -> Self {
        Self {
            device,
            shader_registry,
            pipelines: RwLock::new(HashMap::new()),
        }
    }

    /// Get or create a compute pipeline for the named shader.
    pub fn get_or_create(
        &self,
        shader_name: &str,
        bind_group_layout: wgpu::BindGroupLayout,
    ) -> Result<Arc<GpuPipeline>, PipelineError> {
        let key = shader_name.to_string();

        // Check cache
        {
            let cache = self.pipelines.read().unwrap();
            if let Some(pipeline) = cache.get(&key) {
                return Ok(pipeline.clone());
            }
        }

        // Compile shader
        let shader_module = self
            .shader_registry
            .compile(&self.device, shader_name)
            .map_err(|e| PipelineError::Shader(e.to_string()))?;

        let shader_source = self
            .shader_registry
            .get(shader_name)
            .ok_or_else(|| PipelineError::ShaderNotFound(shader_name.to_string()))?;

        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(&format!("{}_layout", shader_name)),
                bind_group_layouts: &[&bind_group_layout],
                push_constant_ranges: &[],
            });

        let pipeline = self
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(shader_name),
                layout: Some(&pipeline_layout),
                module: &shader_module,
                entry_point: Some(shader_source.entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            });

        let gpu_pipeline = Arc::new(GpuPipeline {
            pipeline,
            bind_group_layout,
            entry_point: shader_source.entry_point.to_string(),
        });

        // Cache it
        {
            let mut cache = self.pipelines.write().unwrap();
            cache.insert(key, gpu_pipeline.clone());
        }

        Ok(gpu_pipeline)
    }

    /// Get the number of cached pipelines.
    pub fn len(&self) -> usize {
        self.pipelines.read().unwrap().len()
    }

    /// Check if the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.pipelines.read().unwrap().is_empty()
    }

    /// Clear the pipeline cache (e.g., on device reset).
    pub fn clear(&self) {
        self.pipelines.write().unwrap().clear();
    }
}

/// Dispatch a compute pipeline over a 2D grid.
pub fn dispatch_2d(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &GpuPipeline,
    bind_group: &wgpu::BindGroup,
    width: u32,
    height: u32,
) {
    let workgroup_size = 8; // Matches @workgroup_size(8, 8) in shaders
    let x_groups = width.div_ceil(workgroup_size);
    let y_groups = height.div_ceil(workgroup_size);

    let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("compute_pass"),
        timestamp_writes: None,
    });
    compute_pass.set_pipeline(pipeline.pipeline());
    compute_pass.set_bind_group(0, bind_group, &[]);
    compute_pass.dispatch_workgroups(x_groups, y_groups, 1);
}

/// Helper to create a storage texture for compute output.
pub fn create_storage_texture(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Helper to create an input texture from f32 RGB data.
pub fn create_input_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    data: &[f32],
    width: u32,
    height: u32,
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });

    // Convert RGB to RGBA
    let pixel_count = (width * height) as usize;
    let mut rgba_data = vec![0.0f32; pixel_count * 4];
    for i in 0..pixel_count {
        rgba_data[i * 4] = data[i * 3];
        rgba_data[i * 4 + 1] = data[i * 3 + 1];
        rgba_data[i * 4 + 2] = data[i * 3 + 2];
        rgba_data[i * 4 + 3] = 1.0;
    }

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&rgba_data),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4 * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    texture
}

/// Helper to read back texture data as f32 RGB.
pub fn read_texture_data(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<f32> {
    let bytes_per_pixel = 4 * 4; // RGBA f32
    let buffer_size = (width * height * bytes_per_pixel) as u64;

    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback_buffer"),
        size: buffer_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("readback_encoder"),
    });

    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * bytes_per_pixel),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    queue.submit(std::iter::once(encoder.finish()));

    // Map and read (blocking)
    let buffer_slice = buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer_slice.map_async(wgpu::MapMode::Read, move |result| {
        tx.send(result).unwrap();
    });
    let _ = device.poll(wgpu::Maintain::Wait);
    rx.recv().unwrap().unwrap();

    let data = buffer_slice.get_mapped_range();
    let rgba_data: &[f32] = bytemuck::cast_slice(&data);

    // Convert RGBA to RGB
    let pixel_count = (width * height) as usize;
    let mut rgb_data = vec![0.0f32; pixel_count * 3];
    for i in 0..pixel_count {
        rgb_data[i * 3] = rgba_data[i * 4];
        rgb_data[i * 3 + 1] = rgba_data[i * 4 + 1];
        rgb_data[i * 3 + 2] = rgba_data[i * 4 + 2];
    }

    drop(data);
    buffer.unmap();

    rgb_data
}

/// Pipeline-related errors.
#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error("Shader error: {0}")]
    Shader(String),

    #[error("Shader not found: {0}")]
    ShaderNotFound(String),

    #[error("Pipeline creation failed: {0}")]
    CreationFailed(String),

    #[error("Dispatch failed: {0}")]
    DispatchFailed(String),
}

impl From<ShaderError> for PipelineError {
    fn from(e: ShaderError) -> Self {
        PipelineError::Shader(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dispatch_div_ceil() {
        // Test that div_ceil works correctly for workgroup computation
        assert_eq!(16u32.div_ceil(8), 2);
        assert_eq!(17u32.div_ceil(8), 3);
        assert_eq!(8u32.div_ceil(8), 1);
        assert_eq!(1u32.div_ceil(8), 1);
    }
}
