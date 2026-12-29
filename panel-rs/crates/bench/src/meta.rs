//! Environment detection for comparable benchmark rows (GPU, RAM, CPU, build).

use serde_json::{json, Map, Value};

pub async fn detect() -> Map<String, Value> {
    let mut m = Map::new();
    if let Some(gpu) = gpu_info() {
        m.insert("gpu".into(), gpu);
    }
    if let Some(ram) = host_ram_mb() {
        m.insert("host_ram_mb".into(), json!(ram));
    }
    if let Some(cpu) = cpu_model() {
        m.insert("cpu".into(), json!(cpu));
    }
    m.insert("bench".into(), json!(format!("llmnpu-bench {}", env!("CARGO_PKG_VERSION"))));
    m
}

fn gpu_info() -> Option<Value> {
    let out = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let gpus: Vec<Value> = text
        .lines()
        .filter_map(|l| {
            let parts: Vec<&str> = l.split(',').map(|s| s.trim()).collect();
            if parts.len() < 3 {
                return None;
            }
            Some(json!({
                "name": parts[0],
                "vram_mb": parts[1].parse::<u64>().ok(),
                "driver": parts[2],
            }))
        })
        .collect();
    if gpus.is_empty() {
        return None;
    }
    if gpus.len() == 1 {
        Some(gpus.into_iter().next().unwrap())
    } else {
        Some(json!({
            "count": gpus.len(),
            "gpus": gpus,
        }))
    }
}

fn host_ram_mb() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb / 1024);
        }
    }
    None
}

fn cpu_model() -> Option<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("model name") {
            if let Some(v) = rest.split_once(':').map(|(_, v)| v.trim()) {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Compact summary of llama-server's /props (ctx, slots, model path).
pub async fn fetch_props(http: &reqwest::Client, base: &str) -> Option<Value> {
    let url = format!("{base}/props");
    let v: Value = http
        .get(&url)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let mut s = Map::new();
    if let Some(p) = v.get("model_path").and_then(|x| x.as_str()) {
        // keep only the file name — full path leaks host layout into shared jsonl
        let name = p.rsplit(['/', '\\']).next().unwrap_or(p);
        s.insert("model_file".into(), json!(name));
    }
    if let Some(ctx) = v
        .pointer("/default_generation_settings/n_ctx")
        .and_then(|x| x.as_u64())
    {
        s.insert("n_ctx".into(), json!(ctx));
    }
    if let Some(slots) = v.get("total_slots").and_then(|x| x.as_u64()) {
        s.insert("total_slots".into(), json!(slots));
    }
    if s.is_empty() { None } else { Some(Value::Object(s)) }
}
