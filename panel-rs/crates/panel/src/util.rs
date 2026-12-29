//! Shared helpers ported from panel.py (log tails, job ledger, probes).

use crate::config::Config;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct ArchiveCache {
    stamp: f64,
    mark: Vec<(String, f64)>,
    counts: Option<HashMap<String, i64>>,
}
static ARCHIVE_CACHE: LazyLock<Mutex<ArchiveCache>> = LazyLock::new(|| {
    Mutex::new(ArchiveCache {
        stamp: 0.0,
        mark: Vec::new(),
        counts: None,
    })
});

pub fn now_ts() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// CPython-style `round(x, n)`: correctly rounded decimal, ties-to-even.
pub fn round_dec(x: f64, n: usize) -> f64 {
    format!("{:.*}", n, x).parse().unwrap_or(x)
}

/// Last lines of a file without reading all of it (panel.py `_read_tail`).
pub fn read_tail(path: &Path, max_bytes: u64) -> Vec<String> {
    let Ok(mut f) = File::open(path) else {
        return vec![];
    };
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = size.saturating_sub(max_bytes);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return vec![];
    }
    let mut buf = Vec::new();
    if f.read_to_end(&mut buf).is_err() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text.lines().map(|s| s.to_string()).collect();
    if size > max_bytes && !lines.is_empty() {
        lines.remove(0); // first line is probably cut
    }
    lines
}

/// Default-gateway IP — panel.py shells out to `ip route`; we read /proc/net/route.
pub fn gateway_ip() -> String {
    let Ok(text) = std::fs::read_to_string("/proc/net/route") else {
        return String::new();
    };
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3
            && cols[1] == "00000000"
            && let Ok(raw) = u32::from_str_radix(cols[2], 16)
        {
            let b = raw.to_le_bytes();
            return format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]);
        }
    }
    String::new()
}

/// TCP reachability probe (panel.py `_decide_up` / `_stt_engine` style).
pub async fn probe_tcp(host: &str, port: u16, timeout: Duration) -> bool {
    if host.is_empty() {
        return false;
    }
    matches!(
        tokio::time::timeout(timeout, tokio::net::TcpStream::connect((host, port))).await,
        Ok(Ok(_))
    )
}

/// HTTP 200 probe (panel.py `_http_ok`).
pub async fn probe_http(http: &reqwest::Client, url: &str, timeout: Duration) -> bool {
    match tokio::time::timeout(timeout, http.get(url).send()).await {
        Ok(Ok(r)) => r.status() == reqwest::StatusCode::OK,
        _ => false,
    }
}

fn llm_statuses() -> [&'static str; 6] {
    ["done", "error", "refused", "aborted", "running", "queued"]
}

fn read_jobs_json(cfg: &Config) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(cfg.jobs_file()) else {
        return vec![];
    };
    let Ok(data) = serde_json::from_str::<Value>(&text) else {
        return vec![];
    };
    data.get("jobs")
        .and_then(|j| j.as_array())
        .cloned()
        .unwrap_or_default()
}

/// Last `limit` finished + active LLM gateway jobs (panel.py `_llm_jobs`).
pub fn llm_jobs(cfg: &Config, limit: usize) -> Vec<Value> {
    let jobs = read_jobs_json(cfg);
    let status_of = |j: &Value| {
        j.get("status")
            .and_then(|s| s.as_str())
            .unwrap_or("done")
            .to_string()
    };
    let mut active: Vec<&Value> = jobs
        .iter()
        .filter(|j| matches!(status_of(j).as_str(), "running" | "queued"))
        .collect();
    active.sort_by(|a, b| {
        let ts = |v: &Value| v.get("ts").and_then(|x| x.as_f64()).unwrap_or(0.0);
        ts(a)
            .partial_cmp(&ts(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let finished: Vec<&Value> = jobs
        .iter()
        .rev()
        .filter(|j| !matches!(status_of(j).as_str(), "running" | "queued"))
        .take(limit)
        .collect();

    let now = now_ts();
    let mut out = Vec::new();
    for j in active.into_iter().chain(finished) {
        let status = status_of(j);
        let dur = j.get("duration").and_then(|x| x.as_f64());
        let detail = j
            .get("detail")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let elapsed = if status == "queued" || dur.is_none() {
            let ts = j.get("ts").and_then(|x| x.as_f64()).unwrap_or(now);
            now - ts
        } else {
            dur.unwrap_or(0.0)
        };
        let mut line = detail.clone();
        if status == "running"
            && let Some(wait) = j.get("wait")
        {
            let wait_s = match wait {
                Value::Number(n) => n.to_string(),
                Value::String(s) => s.clone(),
                _ => wait.to_string(),
            };
            line = if detail.is_empty() {
                format!("waited {wait_s}s")
            } else {
                format!("waited {wait_s}s · {detail}")
            };
        }
        let mapped_status = match status.as_str() {
            "queued" | "running" | "refused" | "error" | "aborted" => status.clone(),
            _ => "done".to_string(),
        };
        out.push(json!({
            "id": format!("llm{}", j.get("id").and_then(|x| x.as_i64()).unwrap_or(0)),
            "kind": "llm",
            "label": format!("LLM · {} → {}",
                j.get("model").and_then(|x| x.as_str()).unwrap_or(""),
                j.get("decision").and_then(|x| x.as_str()).unwrap_or("")),
            "status": mapped_status,
            "elapsed": elapsed as i64,
            "result": detail,
            "log": if line.is_empty() { json!([]) } else { json!([line]) },
        }));
    }
    out
}

/// Job counters: archive totals + live in-flight jobs (panel.py `_llm_counts`).
pub fn llm_counts(cfg: &Config) -> Value {
    let statuses = llm_statuses();
    let mut cnt: std::collections::BTreeMap<&str, i64> =
        statuses.iter().map(|s| (*s, 0i64)).collect();

    for j in read_jobs_json(cfg) {
        let s = j
            .get("status")
            .and_then(|x| x.as_str())
            .unwrap_or("error")
            .to_string();
        if matches!(s.as_str(), "running" | "queued")
            && let Some(c) = cnt.get_mut(s.as_str())
        {
            *c += 1;
        }
    }

    let now = now_ts();
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(cfg.run_dir()) {
        paths = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("jobs-") && n.ends_with(".jsonl"))
                    .unwrap_or(false)
            })
            .collect();
        paths.sort();
    }
    let mark: Vec<(String, f64)> = paths
        .iter()
        .filter_map(|path| {
            let meta = std::fs::metadata(path).ok()?;
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            Some((path.file_name()?.to_string_lossy().into_owned(), mtime))
        })
        .collect();
    let cached = {
        let cache = ARCHIVE_CACHE.lock().unwrap();
        if cache.counts.is_some() && cache.mark == mark && now - cache.stamp < 30.0 {
            cache.counts.clone()
        } else {
            None
        }
    };
    let arch: HashMap<String, i64> = if let Some(cached) = cached {
        cached
    } else {
        let mut counts: HashMap<String, i64> =
            statuses.iter().map(|s| ((*s).to_owned(), 0i64)).collect();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            for line in text.lines() {
                if let Ok(v) = serde_json::from_str::<Value>(line) {
                    let s = v
                        .get("status")
                        .and_then(|x| x.as_str())
                        .unwrap_or("error")
                        .to_string();
                    if statuses.contains(&s.as_str()) {
                        *counts.entry(s).or_insert(0) += 1;
                    }
                }
            }
        }
        let mut cache = ARCHIVE_CACHE.lock().unwrap();
        cache.stamp = now;
        cache.mark = mark;
        cache.counts = Some(counts.clone());
        counts
    };
    for s in ["done", "error", "refused", "aborted"] {
        if let Some(c) = cnt.get_mut(s) {
            *c += arch.get(s).copied().unwrap_or(0);
        }
    }
    let mut out = serde_json::Map::new();
    let total: i64 = statuses
        .iter()
        .map(|s| cnt.get(s).copied().unwrap_or(0))
        .sum();
    for s in statuses {
        out.insert(s.to_string(), json!(cnt.get(s).copied().unwrap_or(0)));
    }
    out.insert(
        "pending".into(),
        json!(cnt.get("queued").copied().unwrap_or(0)),
    );
    out.insert("total".into(), json!(total));
    Value::Object(out)
}
