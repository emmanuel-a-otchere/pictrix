//! Background job scheduling.
//!
//! Manages background jobs with cancellation, progress reporting,
//! and result delivery via channel-based communication.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Unique job identifier.
pub type JobId = String;

/// Job status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Queued,
    Running,
    Complete,
    Failed,
    Cancelled,
}

/// Progress update from a job.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JobProgress {
    pub job_id: JobId,
    pub progress: f32,
    pub message: String,
}

/// Result of a completed job.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JobResult {
    pub job_id: JobId,
    pub status: JobStatus,
    pub data: Option<Vec<u8>>,
    pub error: Option<String>,
}

/// Message sent from job thread to scheduler.
#[derive(Clone, Debug)]
pub enum JobMessage {
    Progress(JobProgress),
    Complete(JobResult),
}

/// Handle to a running job.
pub struct JobHandle {
    pub id: JobId,
    cancel_flag: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl JobHandle {
    /// Check if the job has been cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::Relaxed)
    }

    /// Request cancellation of this job.
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }

    /// Wait for the job thread to finish.
    pub fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for JobHandle {
    fn drop(&mut self) {
        self.cancel();
        self.join();
    }
}

/// Internal job entry.
struct JobEntry {
    status: JobStatus,
    progress: f32,
    message: String,
    cancel_flag: Arc<AtomicBool>,
}

/// Background job scheduler.
///
/// Spawns and manages background threads for long-running operations
/// (merge, export, capture). Communicates via channels.
pub struct JobScheduler {
    jobs: Arc<Mutex<HashMap<JobId, JobEntry>>>,
    message_tx: Sender<JobMessage>,
    message_rx: Receiver<JobMessage>,
    handles: Mutex<HashMap<JobId, JobHandle>>,
}

impl JobScheduler {
    pub fn new() -> Self {
        let (message_tx, message_rx) = channel();
        Self {
            jobs: Arc::new(Mutex::new(HashMap::new())),
            message_tx,
            message_rx,
            handles: Mutex::new(HashMap::new()),
        }
    }

    /// Spawn a new background job.
    ///
    /// The closure receives a progress sender and a cancellation flag.
    /// It should periodically check the cancellation flag and send
    /// progress updates.
    pub fn spawn<F>(&self, id: JobId, job: F) -> Result<(), JobError>
    where
        F: FnOnce(Sender<JobMessage>, Arc<AtomicBool>) + Send + 'static,
    {
        let cancel_flag = Arc::new(AtomicBool::new(false));

        {
            let mut jobs = self.jobs.lock().unwrap();
            if jobs.contains_key(&id) {
                return Err(JobError::DuplicateJob(id));
            }
            jobs.insert(
                id.clone(),
                JobEntry {
                    status: JobStatus::Queued,
                    progress: 0.0,
                    message: "Queued".to_string(),
                    cancel_flag: cancel_flag.clone(),
                },
            );
        }

        let tx = self.message_tx.clone();
        let flag = cancel_flag.clone();
        let job_id = id.clone();

        let thread = std::thread::spawn(move || {
            // Mark as running
            job(tx, flag);
        });

        // Update status to running
        {
            let mut jobs = self.jobs.lock().unwrap();
            if let Some(entry) = jobs.get_mut(&id) {
                entry.status = JobStatus::Running;
            }
        }

        let handle = JobHandle {
            id: job_id,
            cancel_flag,
            thread: Some(thread),
        };

        self.handles.lock().unwrap().insert(id, handle);
        Ok(())
    }

    /// Poll for job messages and update state.
    /// Returns the number of messages processed.
    pub fn poll(&self) -> usize {
        let mut count = 0;
        while let Ok(message) = self.message_rx.try_recv() {
            count += 1;
            match message {
                JobMessage::Progress(progress) => {
                    let mut jobs = self.jobs.lock().unwrap();
                    if let Some(entry) = jobs.get_mut(&progress.job_id) {
                        entry.progress = progress.progress;
                        entry.message = progress.message;
                    }
                }
                JobMessage::Complete(result) => {
                    let mut jobs = self.jobs.lock().unwrap();
                    if let Some(entry) = jobs.get_mut(&result.job_id) {
                        entry.status = result.status;
                        entry.progress = if result.status == JobStatus::Complete {
                            1.0
                        } else {
                            entry.progress
                        };
                        if let Some(err) = result.error {
                            entry.message = err;
                        }
                    }
                }
            }
        }
        count
    }

    /// Get the status of a job.
    pub fn status(&self, id: &str) -> Option<JobStatus> {
        self.jobs.lock().unwrap().get(id).map(|e| e.status)
    }

    /// Get the progress of a job.
    pub fn progress(&self, id: &str) -> Option<f32> {
        self.jobs.lock().unwrap().get(id).map(|e| e.progress)
    }

    /// Get the status message of a job.
    pub fn message(&self, id: &str) -> Option<String> {
        self.jobs.lock().unwrap().get(id).map(|e| e.message.clone())
    }

    /// Cancel a job.
    pub fn cancel(&self, id: &str) -> bool {
        if let Some(entry) = self.jobs.lock().unwrap().get(id) {
            entry.cancel_flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    /// Get all active (queued or running) job IDs.
    pub fn active_jobs(&self) -> Vec<JobId> {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, e)| matches!(e.status, JobStatus::Queued | JobStatus::Running))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Get the count of active jobs.
    pub fn active_count(&self) -> usize {
        self.active_jobs().len()
    }

    /// Wait for all jobs to complete.
    pub fn wait_all(&self) {
        let mut handles = self.handles.lock().unwrap();
        for (_, mut handle) in handles.drain() {
            handle.join();
        }
    }

    /// Clean up completed jobs.
    pub fn cleanup_completed(&self) {
        let mut jobs = self.jobs.lock().unwrap();
        jobs.retain(|_, e| matches!(e.status, JobStatus::Queued | JobStatus::Running));
    }
}

impl Default for JobScheduler {
    fn default() -> Self {
        Self::new()
    }
}

/// Job scheduler errors.
#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error("Duplicate job ID: {0}")]
    DuplicateJob(JobId),

    #[error("Job not found: {0}")]
    NotFound(JobId),

    #[error("Job spawn failed: {0}")]
    SpawnFailed(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_job_scheduler_spawn() {
        let scheduler = JobScheduler::new();

        scheduler
            .spawn("job-1".to_string(), |tx, _cancel| {
                let _ = tx.send(JobMessage::Progress(JobProgress {
                    job_id: "job-1".to_string(),
                    progress: 0.5,
                    message: "Halfway".to_string(),
                }));
                let _ = tx.send(JobMessage::Complete(JobResult {
                    job_id: "job-1".to_string(),
                    status: JobStatus::Complete,
                    data: None,
                    error: None,
                }));
            })
            .unwrap();

        // Wait a bit for the thread
        std::thread::sleep(Duration::from_millis(50));

        scheduler.poll();
        assert_eq!(scheduler.status("job-1"), Some(JobStatus::Complete));
    }

    #[test]
    fn test_job_scheduler_duplicate() {
        let scheduler = JobScheduler::new();

        scheduler.spawn("job-1".to_string(), |_, _| {}).unwrap();

        let result = scheduler.spawn("job-1".to_string(), |_, _| {});
        assert!(matches!(result, Err(JobError::DuplicateJob(_))));
    }

    #[test]
    fn test_job_cancellation() {
        let scheduler = JobScheduler::new();
        let cancel_seen = Arc::new(AtomicBool::new(false));
        let cancel_seen_clone = cancel_seen.clone();

        scheduler
            .spawn("job-1".to_string(), move |_tx, cancel| {
                // Simulate work and check cancellation
                for _ in 0..10 {
                    if cancel.load(Ordering::Relaxed) {
                        cancel_seen_clone.store(true, Ordering::Relaxed);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            })
            .unwrap();

        scheduler.cancel("job-1");
        std::thread::sleep(Duration::from_millis(100));

        assert!(cancel_seen.load(Ordering::Relaxed));
    }

    #[test]
    fn test_job_progress_tracking() {
        let scheduler = JobScheduler::new();

        scheduler
            .spawn("job-1".to_string(), |tx, _| {
                for i in 0..5 {
                    let _ = tx.send(JobMessage::Progress(JobProgress {
                        job_id: "job-1".to_string(),
                        progress: (i + 1) as f32 / 5.0,
                        message: format!("Step {}", i + 1),
                    }));
                    std::thread::sleep(Duration::from_millis(5));
                }
                let _ = tx.send(JobMessage::Complete(JobResult {
                    job_id: "job-1".to_string(),
                    status: JobStatus::Complete,
                    data: None,
                    error: None,
                }));
            })
            .unwrap();

        std::thread::sleep(Duration::from_millis(100));
        scheduler.poll();

        assert_eq!(scheduler.status("job-1"), Some(JobStatus::Complete));
        assert_eq!(scheduler.progress("job-1"), Some(1.0));
    }

    #[test]
    fn test_job_failure() {
        let scheduler = JobScheduler::new();

        scheduler
            .spawn("job-1".to_string(), |tx, _| {
                let _ = tx.send(JobMessage::Complete(JobResult {
                    job_id: "job-1".to_string(),
                    status: JobStatus::Failed,
                    data: None,
                    error: Some("Something went wrong".to_string()),
                }));
            })
            .unwrap();

        std::thread::sleep(Duration::from_millis(50));
        scheduler.poll();

        assert_eq!(scheduler.status("job-1"), Some(JobStatus::Failed));
        assert_eq!(
            scheduler.message("job-1"),
            Some("Something went wrong".to_string())
        );
    }

    #[test]
    fn test_active_jobs() {
        let scheduler = JobScheduler::new();

        scheduler
            .spawn("job-1".to_string(), |_, _| {
                std::thread::sleep(Duration::from_millis(200));
            })
            .unwrap();

        scheduler
            .spawn("job-2".to_string(), |_, _| {
                std::thread::sleep(Duration::from_millis(200));
            })
            .unwrap();

        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(scheduler.active_count(), 2);

        scheduler.wait_all();
    }

    #[test]
    fn test_job_handle_cancel() {
        let flag = Arc::new(AtomicBool::new(false));
        let handle = JobHandle {
            id: "test".to_string(),
            cancel_flag: flag.clone(),
            thread: None,
        };

        assert!(!handle.is_cancelled());
        handle.cancel();
        assert!(handle.is_cancelled());
        assert!(flag.load(Ordering::Relaxed));
    }
}
