//! Staff validation for exact submission ZIPs.

use serde::Serialize;
use std::{future::Future, io, path::Path};

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Passed,
    Rejected,
    WorkerError,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Package,
    Protocol,
    Trial,
}

#[derive(Serialize)]
struct FaultLocation {
    hand: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    street: Option<bot_protocol::Street>,
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<usize>,
}

#[derive(Serialize)]
pub struct SubmissionReport {
    status: Status,
    stage: Stage,
    zip_sha256: Option<String>,
    image_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fault: Option<FaultLocation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stderr_tail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hands_played: Option<u32>,
}

impl SubmissionReport {
    pub fn exit_code(&self) -> u8 {
        match self.status {
            Status::Passed => 0,
            Status::Rejected => 1,
            Status::WorkerError => 2,
        }
    }
}

pub async fn validate_submission(
    path: &Path,
    image: &str,
    cancellation: impl Future<Output = io::Result<u8>>,
) -> SubmissionReport {
    let mut report = SubmissionReport {
        status: Status::WorkerError,
        stage: Stage::Package,
        zip_sha256: None,
        image_id: None,
        reason: None,
        detail: None,
        fault: None,
        stderr_tail: None,
        hands_played: None,
    };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    linux::validate(path, image, cancellation, &mut report).await;
    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    {
        let _ = (
            path,
            image,
            cancellation,
            Status::Passed,
            Status::Rejected,
            Stage::Protocol,
            Stage::Trial,
        );
        report.reason = Some("unsupported_host");
    }
    report
}
