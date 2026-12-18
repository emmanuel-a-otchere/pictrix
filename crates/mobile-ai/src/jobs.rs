//! AI job scheduling — worker threads with slot-based serialization.
//!
//! AI inference jobs run on dedicated worker threads. The process-wide
//! [`ModelSlot`](crate::slot::ModelSlot) ensures only one model load unit
//! runs at a time.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Status of an AI job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiJobStatus {
    Queued,
    LoadingModel,
    Running,
    Complete,
    Failed,
    Cancelled,
}

/// An AI inference job.
#[derive(Clone, Debug)]
pub struct AiJob {
    /// Unique job identifier.
    pub id: String,
    /// Model ID to use.
    pub model_id: String,
    /// Job type (e.g., "denoise", "ghost_detect", "scene_classify").
    pub job_type: String,
    /// Input data (image bytes, etc.).
    pub input: Vec<u8>,
    /// Input dimensions.
    pub width: u32,
    pub height: u32,
    /// Current status.
    pub status: AiJobStatus,
    /// Progress (0.0 - 1.0).
    pub progress: f32,
    /// Result data (if complete).
    pub result: Option<Vec<u8>>,
    /// Error message (if failed).
    pub error: Option<String>,
}

impl AiJob {
    /// Create a new AI job.
    pub fn new(
        id: String,
        model_id: String,
        job_type: String,
        input: Vec<u8>,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            id,
            model_id,
            job_type,
            input,
            width,
            height,
            status: AiJobStatus::Queued,
            progress: 0.0,
            result: None,
            error: None,
        }
    }
}

/// Handle to a running AI job.
pub struct AiJobHandle {
    pub id: String,
    status: Arc<Mutex<AiJobStatus>>,
    progress: Arc<Mutex<f32>>,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
}

impl AiJobHandle {
    /// Get the current job status.
    pub fn status(&self) -> AiJobStatus {
        *self.status.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Get the current progress.
    pub fn progress(&self) -> f32 {
        *self.progress.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Cancel the job.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Check if the job was cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Scheduler for AI inference jobs.
///
/// Manages a queue of AI jobs and dispatches them to worker threads.
/// The process-wide model slot ensures jobs run sequentially.
pub struct AiJobScheduler {
    jobs: Arc<Mutex<Vec<AiJob>>>,
    next_id: AtomicUsize,
}

impl AiJobScheduler {
    /// Create a new job scheduler.
    pub fn new() -> Self {
        Self {
            jobs: Arc::new(Mutex::new(Vec::new())),
            next_id: AtomicUsize::new(0),
        }
    }

    /// Submit a new AI job. Returns a handle for tracking progress.
    pub fn submit(
        &self,
        model_id: String,
        job_type: String,
        input: Vec<u8>,
        width: u32,
        height: u32,
    ) -> AiJobHandle {
        let id = format!("ai-job-{}", self.next_id.fetch_add(1, Ordering::SeqCst));
        log::info!("[AI] Job submitted: {} ({})", id, job_type);

        let job = AiJob::new(id.clone(), model_id, job_type, input, width, height);

        let status = Arc::new(Mutex::new(AiJobStatus::Queued));
        let progress = Arc::new(Mutex::new(0.0f32));
        let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));

        if let Ok(mut jobs) = self.jobs.lock() {
            jobs.push(job);
        }

        AiJobHandle {
            id,
            status,
            progress,
            cancelled,
        }
    }

    /// Get the number of queued jobs.
    pub fn queue_length(&self) -> usize {
        self.jobs
            .lock()
            .map(|j| j.len())
            .unwrap_or(0)
    }

    /// Process the next job in the queue.
    ///
    /// In a real implementation, this would:
    /// 1. Acquire the model slot
    /// 2. Load the ONNX model
    /// 3. Run inference
    /// 4. Return the result
    pub fn process_next(&self) -> Option<AiJob> {
        let mut jobs = self.jobs.lock().ok()?;
        if jobs.is_empty() {
            return None;
        }
        Some(jobs.remove(0))
    }
}

impl Default for AiJobScheduler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_job_creation() {
        let job = AiJob::new(
            "job-1".to_string(),
            "greycard-fast".to_string(),
            "denoise".to_string(),
            vec![0u8; 100],
            64,
            64,
        );
        assert_eq!(job.status, AiJobStatus::Queued);
        assert_eq!(job.progress, 0.0);
        assert!(job.result.is_none());
    }

    #[test]
    fn test_scheduler_submit() {
        let scheduler = AiJobScheduler::new();
        let handle = scheduler.submit(
            "greycard-fast".to_string(),
            "denoise".to_string(),
            vec![0u8; 100],
            64,
            64,
        );
        assert_eq!(handle.status(), AiJobStatus::Queued);
        assert_eq!(scheduler.queue_length(), 1);
    }

    #[test]
    fn test_scheduler_process_next() {
        let scheduler = AiJobScheduler::new();
        scheduler.submit(
            "greycard-fast".to_string(),
            "denoise".to_string(),
            vec![0u8; 100],
            64,
            64,
        );
        assert_eq!(scheduler.queue_length(), 1);

        let job = scheduler.process_next();
        assert!(job.is_some());
        assert_eq!(scheduler.queue_length(), 0);
    }

    #[test]
    fn test_job_handle_cancel() {
        let scheduler = AiJobScheduler::new();
        let handle = scheduler.submit(
            "greycard-fast".to_string(),
            "denoise".to_string(),
            vec![0u8; 100],
            64,
            64,
        );
        assert!(!handle.is_cancelled());
        handle.cancel();
        assert!(handle.is_cancelled());
    }

    #[test]
    fn test_multiple_jobs_sequential_ids() {
        let scheduler = AiJobScheduler::new();
        let h1 = scheduler.submit("m".to_string(), "t".to_string(), vec![], 1, 1);
        let h2 = scheduler.submit("m".to_string(), "t".to_string(), vec![], 1, 1);
        assert_ne!(h1.id, h2.id);
        assert_eq!(scheduler.queue_length(), 2);
    }
}
