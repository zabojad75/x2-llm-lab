//! Windows process / launcher helpers ported from `panel.py`.

use crate::catalog;
use crate::config::Config;
use crate::util;
use std::collections::HashMap;
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};
use tokio::process::Command;

const NPU_SCOPE_PS: &str = "Get-CimInstance Win32_Process -Filter \"Name='geniex.exe'\" | Where-Object { $_.CommandLine -match 'llmnpu.geniex.(engines|models)' }";

async fn run_capture(program: &str, args: &[String], timeout: Duration) -> Option<Output> {
    let mut command = Command::new(program);
    command.args(args).kill_on_drop(true);
    match tokio::time::timeout(timeout, command.output()).await {
        Ok(Ok(output)) => Some(output),
        _ => None,
    }
}

async fn cmd_capture(cfg: &Config, tail: &str, timeout: Duration) -> Option<Output> {
    run_capture(cfg.cmd_exe(), &["/c".to_owned(), tail.to_owned()], timeout).await
}

async fn powershell(cfg: &Config, script: &str, timeout: Duration) -> Option<String> {
    let output = run_capture(
        cfg.powershell_exe(),
        &[
            "-NoProfile".to_owned(),
            "-Command".to_owned(),
            script.to_owned(),
        ],
        timeout,
    )
    .await?;
    if !output.status.success() {
        // Python uses text output whenever it is non-empty, even on a
        // non-zero exit (PowerShell often exits 1 for harmless warnings).
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// `{image: Some(true/false/None)}` from a single tasklist call.
pub async fn procs_alive(cfg: &Config, images: &[&str]) -> HashMap<String, Option<bool>> {
    let mut result: HashMap<String, Option<bool>> = images
        .iter()
        .map(|image| ((*image).to_owned(), None))
        .collect();
    let Some(output) = cmd_capture(cfg, "tasklist /NH /FO CSV", Duration::from_secs(10)).await
    else {
        return result;
    };
    if !output.status.success() {
        return result;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.trim().is_empty() {
        return result;
    }
    let running: std::collections::HashSet<String> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| line.split(',').next())
        .map(|name| name.trim_matches('"').to_ascii_lowercase())
        .collect();
    for image in images {
        result.insert(
            (*image).to_owned(),
            Some(running.contains(&image.to_ascii_lowercase())),
        );
    }
    result
}

pub async fn proc_alive(cfg: &Config, image: &str) -> Option<bool> {
    procs_alive(cfg, &[image])
        .await
        .get(image)
        .copied()
        .flatten()
}

/// PIDs LISTENING on a Windows port; optional image filter (lowercase name).
pub async fn port_pids(cfg: &Config, port: u16, image: Option<&str>) -> Vec<u32> {
    let Some(output) = cmd_capture(cfg, "netstat -ano -p tcp", Duration::from_secs(10)).await
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let want_port = port.to_string();
    let mut pids = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 5
            && parts[3] == "LISTENING"
            && parts[1].rsplit(':').next() == Some(want_port.as_str())
            && let Ok(pid) = parts[4].parse::<u32>()
            && !pids.contains(&pid)
        {
            pids.push(pid);
        }
    }
    if pids.is_empty() {
        return pids;
    }
    let Some(image) = image else {
        return pids;
    };
    let Some(output) = cmd_capture(cfg, "tasklist /NH /FO CSV", Duration::from_secs(10)).await
    else {
        return pids;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut names: HashMap<u32, String> = HashMap::new();
    for line in stdout.lines() {
        let cols: Vec<&str> = line.split("\",\"").collect();
        if cols.len() >= 2
            && let Ok(pid) = cols[1].trim_matches('"').parse::<u32>()
        {
            names.insert(pid, cols[0].trim_matches('"').to_ascii_lowercase());
        }
    }
    let want = image.to_ascii_lowercase();
    pids.into_iter()
        .filter(|pid| names.get(pid).is_some_and(|name| name == &want))
        .collect()
}

/// Kill every listener on `port` and wait for the port to be freed.
pub async fn port_kill_sync(cfg: &Config, port: u16, timeout_secs: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        let pids = port_pids(cfg, port, None).await;
        if pids.is_empty() {
            tokio::time::sleep(Duration::from_millis(500)).await;
            return true;
        }
        for pid in pids {
            let _ = cmd_capture(
                cfg,
                &format!("taskkill /F /PID {pid}"),
                Duration::from_secs(10),
            )
            .await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    false
}

pub async fn port_kill_async(cfg: Config, port: u16) {
    tokio::spawn(async move {
        port_kill_sync(&cfg, port, 15).await;
    });
}

pub async fn taskkill_async(cfg: Config, image: &'static str) {
    tokio::spawn(async move {
        let _ = cmd_capture(
            &cfg,
            &format!("taskkill /F /IM {image}"),
            Duration::from_secs(15),
        )
        .await;
    });
}

pub async fn down_wait(cfg: &Config, image: &str, timeout_secs: u64) -> bool {
    let _ = cmd_capture(
        cfg,
        &format!("taskkill /F /IM {image}"),
        Duration::from_secs(15),
    )
    .await;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        if proc_alive(cfg, image).await == Some(false) {
            tokio::time::sleep(Duration::from_millis(500)).await;
            return true;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    false
}

pub async fn npu_pids(cfg: &Config) -> Vec<u32> {
    let script = format!("{NPU_SCOPE_PS} | ForEach-Object {{ $_.ProcessId }}");
    let Some(stdout) = powershell(cfg, &script, Duration::from_secs(10)).await else {
        return Vec::new();
    };
    stdout
        .split_whitespace()
        .filter_map(|part| part.parse::<u32>().ok())
        .collect()
}

pub async fn npu_kill_async(cfg: Config) {
    tokio::spawn(async move {
        let script =
            format!("{NPU_SCOPE_PS} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}");
        let _ = powershell(&cfg, &script, Duration::from_secs(15)).await;
    });
}

pub async fn npu_down_wait(cfg: &Config, timeout_secs: u64) -> bool {
    let script =
        format!("{NPU_SCOPE_PS} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}");
    let _ = powershell(cfg, &script, Duration::from_secs(15)).await;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        if npu_pids(cfg).await.is_empty() {
            tokio::time::sleep(Duration::from_millis(500)).await;
            return true;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    false
}

pub async fn free_ram_gb(cfg: &Config) -> Option<f64> {
    let scripts = [
        "$s=(Get-Counter '\\Memory\\Available MBytes').CounterSamples.CookedValue;if($s){[math]::Round(($s|Measure-Object -Average -ErrorAction SilentlyContinue).Average/1KB,1)}",
        "[math]::Round((Get-CimInstance Win32_PerfRawData_PerfOS_Memory).AvailableBytes/1GB,1)",
        "[math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB,1)",
    ];
    for (index, script) in scripts.iter().enumerate() {
        let Some(stdout) = powershell(cfg, script, Duration::from_secs(20)).await else {
            continue;
        };
        let text = stdout.trim();
        if let Ok(value) = text.parse::<f64>()
            && (value != 0.0 || index == 2)
        {
            return Some(value);
        }
    }
    None
}

pub async fn lane_mem_gb(cfg: &Config, port: u16) -> Option<(f64, f64)> {
    let pids = port_pids(cfg, port, Some("llama-server.exe")).await;
    if pids.is_empty() {
        return None;
    }
    let ids = pids
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let script = format!(
        "$p = Get-Process -Id {ids} -ErrorAction SilentlyContinue; if ($p) {{ [math]::Round(($p | Measure-Object WorkingSet64 -Sum).Sum / 1GB, 1); [math]::Round(($p | Measure-Object PrivateMemorySize64 -Sum).Sum / 1GB, 1) }}"
    );
    let stdout = powershell(cfg, &script, Duration::from_secs(20)).await?;
    let vals: Vec<f64> = stdout
        .split_whitespace()
        .filter_map(|value| value.parse::<f64>().ok())
        .collect();
    if vals.len() >= 2 {
        Some((vals[0], vals[1]))
    } else {
        None
    }
}

pub async fn stt_engine(_cfg: &Config, gateway: &str) -> Option<&'static str> {
    if util::probe_tcp(gateway, 18791, Duration::from_secs(1)).await {
        return Some("npu");
    }
    if util::probe_tcp(gateway, 18790, Duration::from_secs(1)).await {
        return Some("cpp");
    }
    None
}

/// Run a .bat windowless via hidden.vbs (no console, no taskbar entry).
pub fn launch_hidden(cfg: &Config, target: &Path) -> bool {
    let hidden = cfg.win_script("hidden.vbs");
    let mut command = Command::new(cfg.cmd_exe());
    command
        .args([
            "/c",
            "wscript.exe",
            &cfg.to_win(&hidden),
            "cmd",
            "/c",
            &cfg.to_win(target),
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(false);
    match command.spawn() {
        Ok(_) => true,
        Err(e) => {
            eprintln!("launch hidden failed: {e}");
            false
        }
    }
}

pub fn launch_bat(cfg: &Config, script: &Path) {
    let mut command = Command::new(cfg.cmd_exe());
    command
        .args(["/c", &cfg.to_win(script)])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(false);
    let _ = command.spawn();
}

pub async fn launch_powershell_file(cfg: &Config, script: &Path, timeout: Option<Duration>) {
    let args = vec![
        "/c".to_owned(),
        "powershell".to_owned(),
        "-NoProfile".to_owned(),
        "-ExecutionPolicy".to_owned(),
        "Bypass".to_owned(),
        "-File".to_owned(),
        cfg.to_win(script),
    ];
    if let Some(limit) = timeout {
        let _ = run_capture(cfg.cmd_exe(), &args, limit).await;
    } else {
        let mut command = Command::new(cfg.cmd_exe());
        command
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(false);
        let _ = command.spawn();
    }
}

pub fn model_args(cfg: &Config, model_file: &str) -> String {
    let name = model_file.to_lowercase();
    let mut args = Vec::new();
    if name.starts_with("gemma-4") {
        args.push("--reasoning off".to_owned());
    }
    if name.starts_with("qwen_qwen3.6") {
        args.push("-ctk q8_0 -ctv q8_0 -np 1".to_owned());
    }
    if name.starts_with("devstral") {
        args.push(format!(
            "--chat-template-file \"{}\"",
            cfg.to_win(&cfg.models_dir().join("devstral-chat-template.jinja"))
        ));
    }
    args.join(" ")
}

pub fn spec_args(cfg: &Config, model_file: &str, lane: &str) -> String {
    if let Some(sidecar) = catalog::mtp_sidecar(&cfg.models_dir(), model_file) {
        return format!(
            "-md \"{}\" --spec-type draft-mtp --spec-draft-n-max 3 --spec-draft-p-min 0.6",
            cfg.to_win(&sidecar)
        );
    }
    let has_mtp = llmnpu_gguf::read_derived_metadata(cfg.models_dir().join(model_file))
        .map(|derived| derived.has_mtp())
        .unwrap_or(false);
    if lane == "gpu" {
        let spec = if has_mtp {
            "ngram-mod,draft-mtp"
        } else {
            "ngram-mod"
        };
        return format!("--spec-type {spec}");
    }
    if has_mtp {
        return "--spec-type draft-mtp --spec-draft-n-max 3 --spec-draft-p-min 0.6".to_owned();
    }
    String::new()
}

fn jsonc_object_end(text: &str, open_pos: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut i = open_pos;
    let mut in_str = false;
    let mut esc = false;
    let mut line_cmt = false;
    let mut block_cmt = false;
    while i < bytes.len() {
        let c = bytes[i];
        let nxt = bytes.get(i + 1).copied();
        if line_cmt {
            if c == b'\n' {
                line_cmt = false;
            }
        } else if block_cmt {
            if c == b'*' && nxt == Some(b'/') {
                block_cmt = false;
                i += 1;
            }
        } else if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'/' && nxt == Some(b'/') {
            line_cmt = true;
            i += 1;
        } else if c == b'/' && nxt == Some(b'*') {
            block_cmt = true;
            i += 1;
        } else if c == b'"' {
            in_str = true;
        } else if c == b'{' {
            depth += 1;
        } else if c == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Replace the first `"context": <digits>` inside a JSONC object block.
fn replace_context(block: &str, ctx: i64) -> Option<String> {
    let mut search_from = 0;
    while let Some(rel) = block[search_from..].find("\"context\"") {
        let key_start = search_from + rel;
        let after_key = key_start + "\"context\"".len();
        let rest = &block[after_key..];
        let trimmed = rest.trim_start();
        let ws_len = rest.len() - trimmed.len();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let trimmed_val = after_colon.trim_start();
            let val_ws = after_colon.len() - trimmed_val.len();
            let digit_len = trimmed_val
                .char_indices()
                .take_while(|(_, c)| c.is_ascii_digit())
                .map(|(i, c)| i + c.len_utf8())
                .last()
                .unwrap_or(0);
            if digit_len > 0 {
                let digits_start = after_key + ws_len + 1 + val_ws;
                let digits_end = digits_start + digit_len;
                let mut out = String::with_capacity(block.len() + 8);
                out.push_str(&block[..digits_start]);
                out.push_str(&ctx.to_string());
                out.push_str(&block[digits_end..]);
                return Some(out);
            }
        }
        search_from = after_key;
    }
    None
}

/// Patch matching model's `limit.context` in OpenCode config, atomically.
pub fn sync_opencode_ctx(cfg: &Config, alias: &str, ctx: i64) -> (bool, Option<String>) {
    sync_opencode_ctx_file(&cfg.open_code_config(), alias, ctx)
}

pub fn sync_opencode_ctx_file(path: &Path, alias: &str, ctx: i64) -> (bool, Option<String>) {
    if !path.is_file() {
        return (
            false,
            Some(format!("opencode config not found: {}", path.display())),
        );
    }
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) => return (false, Some(e.to_string())),
    };
    let needle = format!("\"{alias}\"");
    let mut search = 0;
    while let Some(rel) = text[search..].find(&needle) {
        let start = search + rel;
        let after_alias = start + needle.len();
        let rest = &text[after_alias..];
        let trimmed = rest.trim_start();
        let ws1 = rest.len() - trimmed.len();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let trimmed_brace = after_colon.trim_start();
            let ws2 = after_colon.len() - trimmed_brace.len();
            if trimmed_brace.starts_with('{') {
                let open_pos = after_alias + ws1 + 1 + ws2;
                if let Some(end) = jsonc_object_end(&text, open_pos) {
                    let block = &text[open_pos..=end];
                    if let Some(new_block) = replace_context(block, ctx) {
                        let new_text =
                            format!("{}{}{}", &text[..open_pos], new_block, &text[end + 1..]);
                        if new_text != text {
                            let tmp = path.with_file_name(format!(
                                "{}.panel.tmp",
                                path.file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("opencode.jsonc")
                            ));
                            if let Err(e) = std::fs::write(&tmp, &new_text) {
                                return (false, Some(e.to_string()));
                            }
                            if let Ok(meta) = std::fs::metadata(path)
                                && let Err(e) = std::fs::set_permissions(&tmp, meta.permissions())
                            {
                                let _ = std::fs::remove_file(&tmp);
                                return (false, Some(e.to_string()));
                            }
                            if let Err(e) = std::fs::rename(&tmp, path) {
                                let _ = std::fs::remove_file(&tmp);
                                return (false, Some(e.to_string()));
                            }
                        }
                        return (true, None);
                    }
                    return (false, None);
                }
            }
        }
        search = after_alias;
    }
    (false, None)
}
