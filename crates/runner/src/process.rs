//! Bounded stdio transport for trusted local bot processes.

use crate::bundle::{Bundle, BundleError};
use bot_protocol::{BotMessage, EngineMessage, MAX_LINE_BYTES, VERSION};
use poker_core::{Action, Decision, HandResult};
use std::collections::VecDeque;
use std::io;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::task::JoinHandle;
use tokio::time::timeout;

pub(crate) const READY_TIMEOUT: Duration = Duration::from_secs(5);
const DECISION_MS: u32 = 100;
const DECISION_TIMEOUT: Duration = Duration::from_millis(DECISION_MS as u64);
const SHUTDOWN_GRACE: Duration = Duration::from_millis(50);
const STDERR_LIMIT: usize = 8192;

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error(transparent)]
    Bundle(#[from] BundleError),
    #[error("could not start the bot runtime: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum Fault {
    #[error("decision timed out")]
    Timeout,
    #[error("readiness handshake timed out")]
    ReadyTimeout,
    #[error("bot stopped reading its input")]
    WriteTimeout,
    #[error("bot closed its protocol stream: {0}")]
    Closed(io::Error),
    #[error("bot did not send a complete protocol message")]
    Incomplete,
    #[error("malformed protocol message: {0}")]
    Malformed(serde_json::Error),
    #[error("bot protocol line exceeds 1 MiB")]
    Oversize,
    #[error("expected {0}")]
    Unexpected(&'static str),
    #[error("illegal action {0:?}")]
    Illegal(Action),
}

impl Fault {
    pub(crate) fn ends_session(&self) -> bool {
        matches!(
            self,
            Self::Incomplete | Self::Oversize | Self::WriteTimeout | Self::Closed(_)
        )
    }
}

pub(crate) struct Process {
    child: Child,
    #[cfg(unix)]
    group: Option<u32>,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    pending: Vec<u8>,
    stderr: Arc<Mutex<VecDeque<u8>>>,
    drain: JoinHandle<()>,
    request_id: u64,
    active: bool,
    _workdir: TempDir,
}

impl Process {
    pub(crate) fn start(bundle: &Bundle) -> Result<Self, LaunchError> {
        let workdir = tempfile::Builder::new()
            .prefix("pokerbots-session-")
            .tempdir()?;
        let mut command = bundle.command(workdir.path())?;
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command.spawn()?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let mut errors = child.stderr.take().expect("stderr is piped");
        let stderr = Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_LIMIT)));
        let tail = Arc::clone(&stderr);
        let drain = tokio::spawn(async move {
            let mut chunk = [0; 4096];
            while let Ok(used @ 1..) = errors.read(&mut chunk).await {
                let mut tail = tail.lock().expect("tail lock");
                let discard = (tail.len() + used).saturating_sub(STDERR_LIMIT);
                tail.drain(..discard);
                tail.extend(&chunk[..used]);
            }
        });

        Ok(Self {
            #[cfg(unix)]
            group: child.id(),
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
            pending: Vec::new(),
            stderr,
            drain,
            request_id: 0,
            active: true,
            _workdir: workdir,
        })
    }

    pub(crate) async fn ready(&mut self, entrant: usize, seat: usize) -> Result<(), Fault> {
        let message = EngineMessage::Hello {
            protocol_version: VERSION,
            entrant,
            seat,
        };
        let deadline = tokio::time::Instant::now() + READY_TIMEOUT;
        self.send(&message, READY_TIMEOUT).await?;
        match tokio::time::timeout_at(deadline, self.read()).await {
            Ok(Ok(BotMessage::Ready {
                protocol_version: VERSION,
            })) => Ok(()),
            Ok(Ok(_)) => Err(Fault::Unexpected("ready with protocol_version 1")),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(Fault::ReadyTimeout),
        }
    }

    pub(crate) async fn action(
        &mut self,
        hand: u32,
        decision: &Decision<'_>,
    ) -> Result<Action, Fault> {
        self.request_id += 1;
        let request_id = self.request_id;
        let message = EngineMessage::request(hand, request_id, DECISION_MS, decision);
        let deadline = tokio::time::Instant::now() + DECISION_TIMEOUT;
        self.send(&message, DECISION_TIMEOUT).await?;
        let response = tokio::time::timeout_at(deadline, async {
            loop {
                match self.read().await? {
                    BotMessage::Action {
                        request_id: id,
                        action,
                    } if id == request_id => {
                        return Ok(Action::from(action));
                    }
                    BotMessage::Action { request_id: id, .. } if id < request_id => {}
                    _ => return Err(Fault::Unexpected("action for the current request_id")),
                }
            }
        })
        .await
        .map_err(|_| Fault::Timeout)??;
        if !decision.legal.allows(response) {
            return Err(Fault::Illegal(response));
        }
        Ok(response)
    }

    pub(crate) async fn hand_result(
        &mut self,
        hand: u32,
        seat: usize,
        result: &HandResult,
    ) -> Result<(), Fault> {
        self.send(&EngineMessage::result(hand, seat, result), DECISION_TIMEOUT)
            .await
    }

    pub(crate) fn active(&self) -> bool {
        self.active
    }

    pub(crate) fn disable(&mut self) {
        self.active = false;
        self.stdin.take();
        self.kill();
    }

    pub(crate) fn stderr_tail(&self) -> String {
        let bytes: Vec<_> = self
            .stderr
            .lock()
            .expect("tail lock")
            .iter()
            .copied()
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub(crate) async fn shutdown(&mut self) {
        if self.active {
            let _ = self.send(&EngineMessage::Goodbye, SHUTDOWN_GRACE).await;
            self.stdin.take();
            // EOF lets a well-behaved bot finish immediately. Keep the group leader
            // unreaped until descendants have been signalled, even if stdout already closed.
            let _ = timeout(
                SHUTDOWN_GRACE,
                tokio::io::copy(&mut self.stdout, &mut tokio::io::sink()),
            )
            .await;
            self.disable();
        }
        let _ = self.child.wait().await;
        if timeout(SHUTDOWN_GRACE, &mut self.drain).await.is_err() {
            self.drain.abort();
        }
    }

    async fn send(&mut self, message: &EngineMessage, budget: Duration) -> Result<(), Fault> {
        let mut bytes = serde_json::to_vec(message).expect("wire messages are serializable");
        bytes.push(b'\n');
        let stdin = self
            .stdin
            .as_mut()
            .expect("active process has a stdin pipe");
        timeout(budget, stdin.write_all(&bytes))
            .await
            .map_err(|_| Fault::WriteTimeout)?
            .map_err(Fault::Closed)
    }

    async fn read(&mut self) -> Result<BotMessage, Fault> {
        loop {
            let chunk = self.stdout.fill_buf().await.map_err(Fault::Closed)?;
            if chunk.is_empty() {
                return Err(Fault::Incomplete);
            }
            let newline = chunk.iter().position(|&byte| byte == b'\n');
            let length = newline.unwrap_or(chunk.len());
            if self.pending.len() + length > MAX_LINE_BYTES {
                return Err(Fault::Oversize);
            }
            self.pending.extend_from_slice(&chunk[..length]);
            self.stdout.consume(length + usize::from(newline.is_some()));
            if newline.is_some() {
                let message = serde_json::from_slice(&self.pending).map_err(Fault::Malformed);
                self.pending.clear();
                return message;
            }
        }
    }

    fn kill(&mut self) {
        #[cfg(unix)]
        if let Some(group) = self.group.take() {
            // The child was spawned into its own process group.
            unsafe {
                libc::kill(-(group as libc::pid_t), libc::SIGKILL);
            }
        }
        let _ = self.child.start_kill();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.kill();
        self.drain.abort();
    }
}
