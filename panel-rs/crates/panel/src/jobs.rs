//! Long-running panel jobs (download / quantize / NPU pull) ported from panel.py.

use crate::catalog::gguf_magic;
use crate::config::Config;
use crate::util::now_ts;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Notify;

#[derive(Clone, Debug, Default)]
pub struct JobEntry {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub status: String,
    pub started: f64,
    pub result: String,
    pub lines: Vec<String>,
    pub cancelled: bool,
    pub cancel: Arc<Notify>,
    pub cancel_flag: Arc<AtomicBool>,
}

impl JobEntry {
    pub fn to_value(&self) -> Value {
        let elapsed = (now_ts() - self.started) as i64;
        let start = self.lines.len().saturating_sub(12);
        json!({
            "id": self.id,
            "kind": self.kind,
            "label": self.label,
            "status": self.status,
            "elapsed": elapsed,
            "result": self.result,
            "log": self.lines[start..],
        })
    }
}

#[derive(Clone, Debug)]
pub enum JobCompletion {
    None,
    Download {
        part: PathBuf,
        final_path: PathBuf,
        expected: Option<u64>,
    },
}

impl JobCompletion {
    fn finish(self) -> Result<String, String> {
        match self {
            JobCompletion::None => Ok(String::new()),
            JobCompletion::Download {
                part,
                final_path,
                expected,
            } => {
                let got = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                let part_name = part
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| part.display().to_string());
                if let Some(expected) = expected
                    && got != expected
                {
                    return Ok(format!("size mismatch {got}/{expected} — kept {part_name}"));
                }
                if gguf_magic(&part).as_ref() != Some(b"GGUF") {
                    return Ok(format!("not a GGUF file ({got} bytes) — kept {part_name}"));
                }
                let final_name = final_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| final_path.display().to_string());
                std::fs::rename(&part, &final_path).map_err(|e| e.to_string())?;
                Ok(format!("saved {final_name}"))
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct JobRegistry {
    jobs: Arc<Mutex<Vec<JobEntry>>>,
}

impl JobRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list(&self) -> Vec<Value> {
        let jobs = self.jobs.lock().unwrap();
        jobs.iter().map(JobEntry::to_value).collect()
    }

    pub fn is_running(&self, kind: &str) -> bool {
        let jobs = self.jobs.lock().unwrap();
        jobs.iter()
            .any(|job| job.kind == kind && job.status == "running")
    }

    fn update<F: FnOnce(&mut JobEntry)>(&self, id: &str, f: F) {
        let mut jobs = self.jobs.lock().unwrap();
        if let Some(job) = jobs.iter_mut().find(|job| job.id == id) {
            f(job);
        }
    }

    fn append_line(&self, id: &str, line: String) {
        self.update(id, |job| {
            job.lines.push(line);
            if job.lines.len() > 400 {
                job.lines.drain(..200);
            }
        });
    }

    /// Spawn a command and track it in the registry. Identical shape to
    /// panel.py `spawn_job`.
    pub fn spawn(
        self: &Arc<Self>,
        kind: &str,
        label: String,
        program: String,
        args: Vec<String>,
        completion: JobCompletion,
    ) -> String {
        let now = now_ts();
        let count = self.jobs.lock().unwrap().len();
        let id = format!(
            "{}-{}-{}",
            kind,
            ((now * 1000.0) as i64).rem_euclid(100_000),
            count
        );
        let cancel = Arc::new(Notify::new());
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let entry = JobEntry {
            id: id.clone(),
            kind: kind.to_owned(),
            label,
            status: "running".to_owned(),
            started: now,
            result: String::new(),
            lines: Vec::new(),
            cancelled: false,
            cancel: cancel.clone(),
            cancel_flag: cancel_flag.clone(),
        };
        self.jobs.lock().unwrap().push(entry);

        let registry = self.clone();
        let job_id = id.clone();
        tokio::spawn(async move {
            let mut command = Command::new(&program);
            command
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
            let mut child = match command.spawn() {
                Ok(child) => child,
                Err(e) => {
                    registry.update(&job_id, |job| {
                        job.status = "error".to_owned();
                        job.result = e.to_string();
                    });
                    return;
                }
            };
            let stdout_task = child.stdout.take().map(|stdout| {
                let registry = registry.clone();
                let id = job_id.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(stdout).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        registry.append_line(&id, line);
                    }
                })
            });
            let stderr_task = child.stderr.take().map(|stderr| {
                let registry = registry.clone();
                let id = job_id.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(stderr).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        registry.append_line(&id, line);
                    }
                })
            });

            let status_result = {
                let wait = child.wait();
                tokio::pin!(wait);
                tokio::select! {
                    status = &mut wait => Some(status),
                    _ = cancel.notified() => None,
                }
            };
            let wait_status = match status_result {
                Some(status) => status.ok(),
                None => {
                    let _ = child.start_kill();
                    let _ = child.wait().await;
                    None
                }
            };
            if let Some(task) = stdout_task {
                let _ = task.await;
            }
            if let Some(task) = stderr_task {
                let _ = task.await;
            }
            let cancelled = cancel_flag.load(Ordering::SeqCst);
            if cancelled {
                registry.update(&job_id, |job| {
                    job.cancelled = true;
                    job.status = "error".to_owned();
                    job.result = "cancelled".to_owned();
                });
                return;
            }
            let Some(status) = wait_status else {
                registry.update(&job_id, |job| {
                    job.status = "error".to_owned();
                    job.result = "process wait failed".to_owned();
                });
                return;
            };
            let code = status.code();
            if status.success() {
                match completion.finish() {
                    Ok(result) => registry.update(&job_id, |job| {
                        job.status = "done".to_owned();
                        job.result = if result.is_empty() {
                            format!("exit {}", code.unwrap_or(0))
                        } else {
                            result
                        };
                    }),
                    Err(e) => registry.update(&job_id, |job| {
                        job.status = "error".to_owned();
                        job.result = e;
                    }),
                }
            } else {
                registry.update(&job_id, |job| {
                    job.status = "error".to_owned();
                    job.result = format!(
                        "exit {}",
                        code.map(|c| c.to_string())
                            .unwrap_or_else(|| "?".to_owned())
                    );
                });
            }
        });
        id
    }

    /// Cancel a running job. Returns `None` when the id does not exist.
    pub async fn cancel(&self, jid: &str, cfg: &Config) -> Option<bool> {
        let (exists, running, kind, cancel, flag) = {
            let mut jobs = self.jobs.lock().unwrap();
            let job = jobs.iter_mut().find(|job| job.id == jid)?;
            let running = job.status == "running";
            if running {
                job.cancelled = true;
                job.cancel_flag.store(true, Ordering::SeqCst);
            }
            (
                true,
                running,
                job.kind.clone(),
                job.cancel.clone(),
                job.cancel_flag.clone(),
            )
        };
        if exists && running {
            cancel.notify_one();
            let _ = flag.load(Ordering::SeqCst);
            match kind.as_str() {
                "quantize" => {
                    let mut command = Command::new(cfg.cmd_exe());
                    command
                        .args(["/c", "taskkill /F /T /IM llama-quantize.exe"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null());
                    let _ = tokio::time::timeout(Duration::from_secs(30), command.status()).await;
                }
                "npull" => {
                    let script = "Get-CimInstance Win32_Process -Filter \"Name='geniex.exe'\" | Where-Object { $_.CommandLine -match ' pull ' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }";
                    let mut command = Command::new(cfg.powershell_exe());
                    command
                        .args(["-NoProfile", "-Command", script])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null());
                    let _ = tokio::time::timeout(Duration::from_secs(30), command.status()).await;
                }
                _ => {}
            }
        }
        Some(true)
    }
}
