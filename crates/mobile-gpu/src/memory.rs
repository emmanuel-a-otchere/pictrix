//! GPU memory budget management for constrained mobile devices.
//!
//! Ported (simplified) from CalibRaw's `memory/` module.
//! Enforces memory limits to prevent OOM crashes on devices with
//! limited RAM (4GB devices are the target minimum).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Memory budget configuration.
///
/// Defines how much GPU memory can be used for different purposes.
/// Defaults are tuned for 4GB RAM devices.
#[derive(Clone, Debug)]
pub struct MemoryBudget {
    /// Maximum total GPU memory usage in bytes.
    pub max_total_bytes: usize,
    /// Maximum bytes for a single texture.
    pub max_texture_bytes: usize,
    /// Maximum bytes for storage buffers.
    pub max_buffer_bytes: usize,
    /// Reserved bytes for the windowing system / OS.
    pub reserved_bytes: usize,
    /// Working set ratio: max fraction of budget for active operations.
    pub working_set_ratio: f32,
    /// Admission ratio: max fraction of budget for admitting new operations.
    pub admission_ratio: f32,
}

impl MemoryBudget {
    /// Create a budget for a device with the given total RAM.
    ///
    /// Uses CalibRaw's heuristic: RAM/8 for working set, RAM/4 for admission.
    pub fn for_device_ram(total_ram_bytes: usize) -> Self {
        let working_set = total_ram_bytes / 8;
        let admission = total_ram_bytes / 4;
        let max_total = working_set.min(admission);

        Self {
            max_total_bytes: max_total,
            max_texture_bytes: max_total / 2,
            max_buffer_bytes: max_total / 2,
            reserved_bytes: total_ram_bytes / 4,
            working_set_ratio: 0.5,
            admission_ratio: 0.25,
        }
    }

    /// Create a conservative budget for low-end devices (4GB RAM).
    pub fn for_low_end() -> Self {
        Self::for_device_ram(4 * 1024 * 1024 * 1024) // 4GB
    }

    /// Create a budget for mid-range devices (8GB RAM).
    pub fn for_mid_range() -> Self {
        Self::for_device_ram(8 * 1024 * 1024 * 1024) // 8GB
    }

    /// Create a budget for high-end devices (16GB+ RAM).
    pub fn for_high_end() -> Self {
        Self::for_device_ram(16 * 1024 * 1024 * 1024) // 16GB
    }

    /// Maximum bytes available for a new operation.
    pub fn available_for_admission(&self, current_usage: usize) -> usize {
        let admission_limit = (self.max_total_bytes as f32 * self.admission_ratio) as usize;
        admission_limit.saturating_sub(current_usage)
    }

    /// Maximum bytes available for working set expansion.
    pub fn available_for_working_set(&self, current_usage: usize) -> usize {
        let working_limit = (self.max_total_bytes as f32 * self.working_set_ratio) as usize;
        working_limit.saturating_sub(current_usage)
    }

    /// Check if an allocation of `bytes` would exceed the budget.
    pub fn would_exceed(&self, current_usage: usize, bytes: usize) -> bool {
        current_usage + bytes > self.max_total_bytes
    }

    /// Estimate bytes needed for an RGBA f32 texture of given dimensions.
    pub fn estimate_texture_bytes(width: u32, height: u32) -> usize {
        width as usize * height as usize * 4 * std::mem::size_of::<f32>()
    }

    /// Estimate bytes needed for an RGB f32 buffer of given dimensions.
    pub fn estimate_rgb_buffer_bytes(width: u32, height: u32) -> usize {
        width as usize * height as usize * 3 * std::mem::size_of::<f32>()
    }
}

impl Default for MemoryBudget {
    fn default() -> Self {
        Self::for_mid_range()
    }
}

/// Tracks GPU memory usage against a budget.
///
/// Thread-safe: can be shared across async tasks.
#[derive(Clone)]
pub struct MemoryTracker {
    budget: MemoryBudget,
    current_usage: Arc<AtomicUsize>,
    peak_usage: Arc<AtomicUsize>,
}

impl MemoryTracker {
    pub fn new(budget: MemoryBudget) -> Self {
        Self {
            budget,
            current_usage: Arc::new(AtomicUsize::new(0)),
            peak_usage: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Get the budget configuration.
    pub fn budget(&self) -> &MemoryBudget {
        &self.budget
    }

    /// Get current memory usage in bytes.
    pub fn current_usage(&self) -> usize {
        self.current_usage.load(Ordering::Relaxed)
    }

    /// Get peak memory usage in bytes.
    pub fn peak_usage(&self) -> usize {
        self.peak_usage.load(Ordering::Relaxed)
    }

    /// Try to reserve `bytes` of memory. Returns false if it would exceed budget.
    pub fn try_reserve(&self, bytes: usize) -> bool {
        loop {
            let current = self.current_usage.load(Ordering::Relaxed);
            if self.budget.would_exceed(current, bytes) {
                return false;
            }
            let new_usage = current + bytes;
            if self
                .current_usage
                .compare_exchange_weak(current, new_usage, Ordering::SeqCst, Ordering::Relaxed)
                .is_ok()
            {
                // Update peak
                loop {
                    let peak = self.peak_usage.load(Ordering::Relaxed);
                    if new_usage <= peak {
                        break;
                    }
                    if self
                        .peak_usage
                        .compare_exchange_weak(peak, new_usage, Ordering::SeqCst, Ordering::Relaxed)
                        .is_ok()
                    {
                        break;
                    }
                }
                return true;
            }
        }
    }

    /// Release `bytes` of previously reserved memory.
    pub fn release(&self, bytes: usize) {
        self.current_usage.fetch_sub(bytes, Ordering::SeqCst);
    }

    /// Reserve memory or return an error.
    pub fn reserve(&self, bytes: usize) -> Result<MemoryReservation, MemoryError> {
        if self.try_reserve(bytes) {
            Ok(MemoryReservation {
                tracker: self.clone(),
                bytes,
            })
        } else {
            Err(MemoryError::BudgetExceeded {
                requested: bytes,
                available: self
                    .budget
                    .max_total_bytes
                    .saturating_sub(self.current_usage()),
            })
        }
    }

    /// Get utilization as a fraction (0.0 - 1.0).
    pub fn utilization(&self) -> f32 {
        self.current_usage() as f32 / self.budget.max_total_bytes as f32
    }

    /// Reset usage counters (for testing).
    #[cfg(test)]
    pub fn reset(&self) {
        self.current_usage.store(0, Ordering::SeqCst);
        self.peak_usage.store(0, Ordering::SeqCst);
    }
}

/// A RAII guard for reserved memory. Releases on drop.
pub struct MemoryReservation {
    tracker: MemoryTracker,
    bytes: usize,
}

impl MemoryReservation {
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

impl Drop for MemoryReservation {
    fn drop(&mut self) {
        self.tracker.release(self.bytes);
    }
}

/// Memory allocation errors.
#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("Memory budget exceeded: requested {requested} bytes, only {available} available")]
    BudgetExceeded { requested: usize, available: usize },

    #[error("Allocation failed: {0}")]
    AllocationFailed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_budget_for_device_ram() {
        let budget = MemoryBudget::for_device_ram(8 * 1024 * 1024 * 1024); // 8GB
        assert!(budget.max_total_bytes > 0);
        assert!(budget.max_total_bytes <= 8 * 1024 * 1024 * 1024 / 4);
    }

    #[test]
    fn test_budget_low_end() {
        let budget = MemoryBudget::for_low_end();
        // 4GB device: working set = 512MB, admission = 1GB, max = 512MB
        assert_eq!(budget.max_total_bytes, 4 * 1024 * 1024 * 1024 / 8);
    }

    #[test]
    fn test_budget_textures_estimate() {
        let bytes = MemoryBudget::estimate_texture_bytes(4096, 4096);
        assert_eq!(bytes, 4096 * 4096 * 4 * 4); // RGBA f32
    }

    #[test]
    fn test_tracker_reserve_release() {
        let tracker = MemoryTracker::new(MemoryBudget::for_low_end());
        assert_eq!(tracker.current_usage(), 0);

        assert!(tracker.try_reserve(1024));
        assert_eq!(tracker.current_usage(), 1024);

        tracker.release(1024);
        assert_eq!(tracker.current_usage(), 0);
    }

    #[test]
    fn test_tracker_budget_exceeded() {
        let budget = MemoryBudget {
            max_total_bytes: 1024,
            max_texture_bytes: 512,
            max_buffer_bytes: 512,
            reserved_bytes: 0,
            working_set_ratio: 0.5,
            admission_ratio: 0.25,
        };
        let tracker = MemoryTracker::new(budget);

        assert!(tracker.try_reserve(512));
        assert!(tracker.try_reserve(512));
        assert!(!tracker.try_reserve(1)); // Would exceed 1024
    }

    #[test]
    fn test_tracker_peak_usage() {
        let tracker = MemoryTracker::new(MemoryBudget::for_low_end());

        tracker.try_reserve(1000);
        tracker.try_reserve(500);
        assert_eq!(tracker.peak_usage(), 1500);

        tracker.release(1000);
        assert_eq!(tracker.current_usage(), 500);
        assert_eq!(tracker.peak_usage(), 1500); // Peak unchanged
    }

    #[test]
    fn test_memory_reservation_raii() {
        let tracker = MemoryTracker::new(MemoryBudget::for_low_end());

        {
            let _reservation = tracker.reserve(2048).unwrap();
            assert_eq!(tracker.current_usage(), 2048);
        } // Reservation dropped here

        assert_eq!(tracker.current_usage(), 0);
    }

    #[test]
    fn test_tracker_utilization() {
        let budget = MemoryBudget {
            max_total_bytes: 1000,
            max_texture_bytes: 500,
            max_buffer_bytes: 500,
            reserved_bytes: 0,
            working_set_ratio: 0.5,
            admission_ratio: 0.25,
        };
        let tracker = MemoryTracker::new(budget);

        tracker.try_reserve(250);
        assert!((tracker.utilization() - 0.25).abs() < 0.01);
    }

    #[test]
    fn test_available_for_admission() {
        let budget = MemoryBudget::for_low_end();
        let available = budget.available_for_admission(0);
        let expected = (budget.max_total_bytes as f32 * budget.admission_ratio) as usize;
        assert_eq!(available, expected);
    }
}
