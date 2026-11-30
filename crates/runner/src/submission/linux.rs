use super::{FaultLocation, Stage, Status, SubmissionReport};
use crate::bundle::{Bundle, BundleError, Runtime, MAX_ZIP_BYTES};
use crate::check::check_protocol;
use crate::process::Process;
use crate::simulate::{validation_trial, FaultLocation as GameLocation, SimulationError};
use crate::PRACTICE_HANDS;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::{DirBuilder, File, OpenOptions};
use std::future::Future;
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::process::Output;
use std::time::Duration;
use tempfile::TempDir;
use tokio::process::Command;
use tokio::time::timeout;

const WORKER_ROOT: &str = "/var/tmp/pokerbots-submission-worker";
const VALIDATION_LABEL: &str = "edu.berkeley.pokerbots.validation";
const JOB_LABEL: &str = "edu.berkeley.pokerbots.job";
const CONTROL_DEADLINE: Duration = Duration::from_secs(10);
const JOB_DEADLINE: Duration = Duration::from_secs(15 * 60);
const TRIAL_SEED_ENV: &str = "POKERBOTS_VALIDATION_SEED";

type JobResult<T> = Result<T, Problem>;

struct Problem {
    status: Status,
    reason: &'static str,
    detail: Option<String>,
    fault: Option<FaultLocation>,
    stderr_tail: Option<String>,
}

impl Problem {
    fn worker(reason: &'static str) -> Self {
        Self {
            status: Status::WorkerError,
            reason,
            detail: None,
            fault: None,
            stderr_tail: None,
        }
    }

    fn rejected(reason: &'static str) -> Self {
        Self {
            status: Status::Rejected,
            reason,
            detail: None,
            fault: None,
            stderr_tail: None,
        }
    }

    fn bot_fault(location: GameLocation, reason: &'static str) -> Self {
        let mut problem = Self::rejected(reason);
        problem.fault = match location {
            GameLocation::Handshake => None,
            GameLocation::Decision {
                hand,
                street,
                action,
            } => Some(FaultLocation {
                hand,
                street: Some(street.into()),
                action: Some(action),
            }),
            GameLocation::HandResult { hand } => Some(FaultLocation {
                hand,
                street: None,
                action: None,
            }),
        };
        problem
    }
}

pub(super) async fn validate(
    path: &Path,
    image: &str,
    cancellation: impl Future<Output = io::Result<u8>>,
    report: &mut SubmissionReport,
) {
    match validate_job(path, image, cancellation, report).await {
        Ok(()) => {
            report.status = Status::Passed;
            report.hands_played = Some(PRACTICE_HANDS);
        }
        Err(problem) => {
            report.status = problem.status;
            report.reason = Some(problem.reason);
            report.detail = problem.detail;
            report.fault = problem.fault;
            report.stderr_tail = problem.stderr_tail;
        }
    }
}

async fn validate_job(
    path: &Path,
    image: &str,
    cancellation: impl Future<Output = io::Result<u8>>,
    report: &mut SubmissionReport,
) -> JobResult<()> {
    if !image.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    }) {
        return Err(Problem::worker("image_id_required"));
    }
    report.image_id = Some(image.to_owned());
    let worker = Worker::acquire(image)?;
    let run = async {
        let bytes = archive_bytes(path)?;
        report.zip_sha256 = Some(format!("{:x}", Sha256::digest(&bytes)));
        let bundle = Bundle::from_submission(&bytes, worker.dir.path()).map_err(bundle_problem)?;
        drop(bytes);
        report.stage = Stage::Protocol;
        worker.preflight().await?;
        let seed = std::env::var(TRIAL_SEED_ENV)
            .ok()
            .and_then(|seed| seed.parse::<u64>().ok())
            .ok_or_else(|| Problem::worker("trial_seed_unconfigured"))?;
        worker.protocol(&bundle).await?;
        report.stage = Stage::Trial;
        worker.trial(&bundle, seed).await
    };
    let result = tokio::select! {
        biased;
        signal = cancellation => Err(Problem::worker(if signal.is_ok() { "interrupted" } else { "signal_setup_failed" })),
        result = timeout(JOB_DEADLINE, run) => result.unwrap_or_else(|_| Err(Problem::worker("job_deadline"))),
    };
    worker.cleanup().await?;
    result
}

fn archive_bytes(path: &Path) -> JobResult<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|error| {
            if error.raw_os_error() == Some(libc::ELOOP) {
                Problem::rejected("expected_zip")
            } else {
                Problem::worker("archive_unreadable")
            }
        })?;
    let metadata = file
        .metadata()
        .map_err(|_| Problem::worker("archive_unreadable"))?;
    if !metadata.is_file() {
        return Err(Problem::rejected("expected_zip"));
    }
    if metadata.len() > MAX_ZIP_BYTES {
        return Err(Problem::rejected("zip_too_large"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_ZIP_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Problem::worker("archive_unreadable"))?;
    if bytes.len() as u64 > MAX_ZIP_BYTES {
        return Err(Problem::rejected("zip_too_large"));
    }
    Ok(bytes)
}

fn bundle_problem(error: BundleError) -> Problem {
    match error {
        BundleError::Io(error)
            if !matches!(
                error.kind(),
                io::ErrorKind::InvalidData
                    | io::ErrorKind::InvalidInput
                    | io::ErrorKind::UnexpectedEof
                    | io::ErrorKind::AlreadyExists
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::IsADirectory
            ) =>
        {
            Problem::worker("archive_staging_failed")
        }
        error => {
            let mut problem = Problem::rejected("invalid_bundle");
            // I/O errors can contain worker information. Keep these diagnostics about the bundle.
            let detail = match error {
                BundleError::Invalid(description) => description,
                BundleError::Zip(error) => error.to_string(),
                BundleError::Manifest(error) => format!("bot.toml: {}", error.message()),
                BundleError::Io(_) => "could not read a file in the ZIP".into(),
            };
            problem.detail = Some(detail.chars().take(240).collect());
            problem
        }
    }
}

struct Worker<'a> {
    image: &'a str,
    dir: TempDir,
    _lock: File,
    docker: &'static str,
    job: String,
    submitted_container: std::cell::Cell<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DockerInfo {
    runtimes: HashMap<String, DockerRuntime>,
    cgroup_version: String,
    memory_limit: bool,
    swap_limit: bool,
    #[serde(rename = "CpuCfsQuota", alias = "CPUCfsQuota")]
    cpu_quota: bool,
    pids_limit: bool,
}

#[derive(Deserialize)]
struct DockerRuntime {
    #[serde(default, rename = "runtimeArgs")]
    args: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ContainerState {
    status: String,
    error: String,
    running: bool,
    exit_code: i32,
    #[serde(rename = "OOMKilled")]
    out_of_memory: bool,
}

impl<'a> Worker<'a> {
    fn acquire(image: &'a str) -> JobResult<Self> {
        let root = Path::new(WORKER_ROOT);
        match DirBuilder::new().mode(0o700).create(root) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(Problem::worker("worker_directory_unavailable")),
        }
        let metadata = root
            .symlink_metadata()
            .map_err(|_| Problem::worker("worker_directory_unavailable"))?;
        // This directory contains submissions and a separate Docker CLI config.
        if !metadata.is_dir()
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.mode() & 0o077 != 0
        {
            return Err(Problem::worker("worker_directory_unavailable"));
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(root.join("worker.lock"))
            .map_err(|_| Problem::worker("worker_lock_unavailable"))?;
        lock.try_lock()
            .map_err(|_| Problem::worker("worker_busy"))?;
        let dir = tempfile::Builder::new()
            .prefix("job-")
            .tempdir_in(root)
            .map_err(|_| Problem::worker("worker_directory_unavailable"))?;
        let job = dir
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .expect("temporary directory has an ASCII name")
            .to_owned();
        let docker = ["/usr/bin/docker", "/usr/local/bin/docker"]
            .into_iter()
            .find(|path| Path::new(path).is_file())
            .ok_or_else(|| Problem::worker("docker_unavailable"))?;
        Ok(Self {
            image,
            dir,
            _lock: lock,
            docker,
            job,
            submitted_container: std::cell::Cell::new(false),
        })
    }

    fn command(&self) -> Command {
        let mut command = Command::new(self.docker);
        command
            .env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .arg("--config")
            .arg(self.dir.path())
            .arg("--host=unix:///var/run/docker.sock")
            .kill_on_drop(true);
        command
    }

    async fn control(&self, args: &[&str], reason: &'static str) -> JobResult<Output> {
        let result = timeout(CONTROL_DEADLINE, self.command().args(args).output()).await;
        match result {
            Ok(Ok(output)) if output.status.success() => Ok(output),
            Ok(Ok(output)) => {
                let text = String::from_utf8_lossy(&output.stderr);
                eprintln!(
                    "Worker diagnostic ({reason}) {}",
                    text.trim()
                        .chars()
                        .take(1024)
                        .collect::<String>()
                        .escape_debug()
                );
                Err(Problem::worker(reason))
            }
            _ => Err(Problem::worker(reason)),
        }
    }

    async fn preflight(&self) -> JobResult<()> {
        let info = self
            .control(&["info", "--format", "{{json .}}"], "docker_unavailable")
            .await?;
        let info: DockerInfo = serde_json::from_slice(&info.stdout).map_err(|error| {
            eprintln!("Worker could not read Docker resource controls ({error})");
            Problem::worker("resource_controls_unavailable")
        })?;
        let runsc = info
            .runtimes
            .get("runsc")
            .ok_or_else(|| Problem::worker("runsc_unavailable"))?;
        if runsc.args.iter().any(|arg| {
            let flag = arg.trim_start_matches('-');
            matches!(
                flag,
                "ignore-cgroups" | "ignore-cgroups=true" | "network=host"
            )
        }) {
            return Err(Problem::worker("unsafe_runsc_configuration"));
        }
        if info.cgroup_version != "2"
            || !(info.memory_limit && info.swap_limit && info.cpu_quota && info.pids_limit)
        {
            return Err(Problem::worker("resource_controls_unavailable"));
        }
        let platform = self
            .control(
                &[
                    "image",
                    "inspect",
                    "--format",
                    "{{.Os}}/{{.Architecture}}",
                    self.image,
                ],
                "image_unavailable",
            )
            .await?;
        if !platform.stdout.trim_ascii().eq(b"linux/amd64") {
            return Err(Problem::worker("image_platform_mismatch"));
        }
        Ok(())
    }

    async fn start(&self, bundle: &Bundle, stage: &str) -> JobResult<(String, Process)> {
        let name = format!("pokerbots-{}-{stage}", self.job);
        let (path, runtime, entrypoint) = bundle.sandbox_files();
        let mount = format!(
            "type=bind,source={},target=/submission,readonly,bind-recursive=disabled",
            path.display()
        );
        let invocation = format!("/submission/{entrypoint}");
        let job_label = format!("{JOB_LABEL}={}", self.job);
        let mut args = vec![
            "create",
            "--name",
            &name,
            "--label",
            VALIDATION_LABEL,
            "--label",
            &job_label,
            "--runtime",
            "runsc",
            "--pull",
            "never",
            "--network",
            "none",
            "--ipc",
            "none",
            "--log-driver",
            "none",
            "--user",
            "65532:65532",
            "--cap-drop",
            "ALL",
            "--security-opt",
            "no-new-privileges:true",
            "--read-only",
            "--cpus",
            "1",
            "--memory",
            "512m",
            "--memory-swap",
            "512m",
            "--pids-limit",
            "32",
            "--ulimit",
            "nproc=32:32",
            "--ulimit",
            "core=0:0",
            "--tmpfs",
            "/tmp:rw,noexec,nosuid,nodev,size=32m,uid=65532,gid=65532,mode=0700",
            "--mount",
            &mount,
            "--workdir",
            "/submission",
            "--env",
            "HOME=/tmp",
            "--env",
            "TMPDIR=/tmp",
            "--env",
            "LANG=C.UTF-8",
            "--interactive",
            "--entrypoint",
            "/usr/bin/python3",
            self.image,
            "-I",
            "-B",
            "/usr/local/libexec/pokerbots-launch.py",
        ];
        match runtime {
            Runtime::Python => args.extend(["/usr/bin/python3", "-s", "-u", "-B", &invocation]),
            Runtime::Native => args.push(&invocation),
        }
        self.submitted_container.set(true);
        self.control(&args, "sandbox_create_failed").await?;
        let mut command = self.command();
        command.args(["start", "--attach", "--interactive", &name]);
        let process =
            Process::attach(command).map_err(|_| Problem::worker("sandbox_attach_failed"))?;
        Ok((name, process))
    }

    async fn protocol(&self, bundle: &Bundle) -> JobResult<()> {
        let (name, mut process) = self.start(bundle, "protocol").await?;
        let failure = check_protocol(&mut process)
            .await
            .err()
            .map(|(location, error)| Problem::bot_fault(location, error.code()));
        self.assess(&name, process, failure).await
    }

    async fn trial(&self, bundle: &Bundle, seed: u64) -> JobResult<()> {
        let (name, process) = self.start(bundle, "trial").await?;
        let (process, result) = validation_trial(process, seed).await;
        let failure = match result {
            Ok(()) => None,
            Err(SimulationError::Bot(fault)) => {
                Some(Problem::bot_fault(fault.location, fault.reason))
            }
            Err(_) => return Err(Problem::worker("trial_failed")),
        };
        self.assess(&name, process, failure).await
    }

    async fn assess(
        &self,
        name: &str,
        mut process: Process,
        mut failure: Option<Problem>,
    ) -> JobResult<()> {
        if failure.is_none() {
            failure = process
                .finish_sandbox()
                .await
                .err()
                .map(|error| Problem::rejected(error.code()));
        }
        let output = self
            .control(
                &["container", "inspect", "--format", "{{json .State}}", name],
                "sandbox_inspect_failed",
            )
            .await?;
        let state: ContainerState = serde_json::from_slice(&output.stdout)
            .map_err(|_| Problem::worker("sandbox_inspect_failed"))?;
        if !state.error.is_empty()
            || matches!(state.status.as_str(), "created" | "dead" | "removing")
        {
            return Err(Problem::worker("sandbox_start_failed"));
        }
        let reason = failure.as_ref().map(|problem| problem.reason);
        if state.running
            && !process.output_limit_reached()
            && matches!(reason, None | Some("stream_closed"))
        {
            return Err(Problem::worker("sandbox_transport_failed"));
        }
        if let Some(code) = if state.out_of_memory {
            Some("memory_limit")
        } else if process.output_limit_reached() {
            Some("output_limit")
        } else if state.exit_code != 0 && matches!(reason, None | Some("stream_closed")) {
            Some("bot_exited")
        } else {
            None
        } {
            failure
                .get_or_insert_with(|| Problem::rejected(code))
                .reason = code;
        }
        if let Some(mut problem) = failure {
            let tail = process.stderr_tail();
            if !tail.is_empty() {
                problem.stderr_tail = Some(tail);
            }
            return Err(problem);
        }
        Ok(())
    }

    async fn cleanup(&self) -> JobResult<()> {
        if !self.submitted_container.get() {
            return Ok(());
        }
        let filter = format!("label={JOB_LABEL}={}", self.job);
        let output = self
            .control(
                &["container", "ls", "--all", "--quiet", "--filter", &filter],
                "sandbox_cleanup_failed",
            )
            .await?;
        let ids = std::str::from_utf8(&output.stdout)
            .map_err(|_| Problem::worker("sandbox_cleanup_failed"))?;
        if !ids.trim().is_empty() {
            let mut args = vec!["container", "rm", "--force"];
            args.extend(ids.split_whitespace());
            self.control(&args, "sandbox_cleanup_failed").await?;
        }
        Ok(())
    }
}
