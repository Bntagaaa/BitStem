//! Sequential multi-track processing queue with stage tracking & cancellation.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum JobSource {
    LocalFile { path: String },
    YouTube { video_id: String, url: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStage {
    Queued,
    Downloading,
    Decoding,
    Separating,
    Done,
    Error,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueueJob {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source: JobSource,
    pub stage: JobStage,
    pub progress: f32,
    pub error: Option<String>,
}

/// Manages sequential FIFO jobs ready for background execution.
#[derive(Debug, Default)]
pub struct SeparationQueue {
    jobs: Vec<QueueJob>,
    next_id: u64,
}

impl SeparationQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, title: String, artist: String, source: JobSource) -> String {
        self.next_id += 1;
        let id = format!("job-{}", self.next_id);
        self.jobs.push(QueueJob {
            id: id.clone(),
            title,
            artist,
            source,
            stage: JobStage::Queued,
            progress: 0.0,
            error: None,
        });
        id
    }

    pub fn jobs(&self) -> &[QueueJob] {
        &self.jobs
    }

    pub fn update_stage(&mut self, id: &str, stage: JobStage, progress: f32) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            job.stage = stage;
            job.progress = progress.clamp(0.0, 1.0);
        }
    }

    pub fn fail(&mut self, id: &str, error: String) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            job.stage = JobStage::Error;
            job.error = Some(error);
        }
    }

    pub fn cancel(&mut self, id: &str) -> bool {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
            if !matches!(job.stage, JobStage::Done | JobStage::Error) {
                job.stage = JobStage::Cancelled;
                return true;
            }
        }
        false
    }

    pub fn next_queued(&self) -> Option<&QueueJob> {
        self.jobs.iter().find(|j| j.stage == JobStage::Queued)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_enqueues_updates_and_cancels() {
        let mut q = SeparationQueue::new();
        let id1 = q.enqueue(
            "Song A".into(),
            "Artist".into(),
            JobSource::LocalFile {
                path: "/tmp/a.mp3".into(),
            },
        );
        let id2 = q.enqueue(
            "Song B".into(),
            "Artist".into(),
            JobSource::YouTube {
                video_id: "dQw4w9WgXcQ".into(),
                url: "https://youtu.be/dQw4w9WgXcQ".into(),
            },
        );
        assert_eq!(q.next_queued().map(|j| j.id.as_str()), Some(id1.as_str()));

        q.update_stage(&id1, JobStage::Separating, 0.5);
        assert_eq!(q.next_queued().map(|j| j.id.as_str()), Some(id2.as_str()));

        assert!(q.cancel(&id2));
        assert_eq!(q.jobs()[1].stage, JobStage::Cancelled);
    }
}
