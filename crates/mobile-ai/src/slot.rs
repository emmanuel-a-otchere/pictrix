//! Process-wide model session slot.
//!
//! Ensures only one model load unit runs at a time across the entire process.
//! This prevents memory exhaustion from loading multiple large ONNX models
//! simultaneously.

use std::sync::{Mutex, MutexGuard, OnceLock};

/// A process-wide slot that ensures only one model session is active.
///
/// AI models can be large (10-100+ MB), and loading multiple simultaneously
/// can exhaust memory on mobile devices. This slot serializes access.
pub struct ModelSlot {
    _guard: MutexGuard<'static, ()>,
}

static SLOT: OnceLock<Mutex<()>> = OnceLock::new();

impl ModelSlot {
    /// Acquire the model slot, blocking until it's available.
    ///
    /// Returns a guard that releases the slot when dropped.
    pub fn acquire() -> Self {
        let mutex = SLOT.get_or_init(|| Mutex::new(()));
        let guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
        log::debug!("[AI] Model slot acquired");
        Self { _guard: guard }
    }

    /// Try to acquire the model slot without blocking.
    ///
    /// Returns `None` if the slot is already held.
    pub fn try_acquire() -> Option<Self> {
        let mutex = SLOT.get_or_init(|| Mutex::new(()));
        match mutex.try_lock() {
            Ok(guard) => {
                log::debug!("[AI] Model slot acquired (try)");
                Some(Self { _guard: guard })
            }
            Err(_) => {
                log::debug!("[AI] Model slot busy");
                None
            }
        }
    }
}

impl Drop for ModelSlot {
    fn drop(&mut self) {
        log::debug!("[AI] Model slot released");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slot_acquire_release() {
        let slot = ModelSlot::acquire();
        drop(slot);
        // Should be able to acquire again
        let _slot2 = ModelSlot::acquire();
    }

    #[test]
    fn test_slot_try_acquire_when_free() {
        let slot = ModelSlot::try_acquire();
        assert!(slot.is_some());
    }

    #[test]
    fn test_slot_try_acquire_when_held() {
        let _slot1 = ModelSlot::acquire();
        let slot2 = ModelSlot::try_acquire();
        assert!(slot2.is_none());
    }
}
