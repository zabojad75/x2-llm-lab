//! Live runtime state, poller, and lifecycle operations ported from panel.py.

use crate::AppState;
use crate::catalog::{self, ModelCatalogEntry};
use crate::config::Config;
use crate::estimate;
use crate::guard::ApiError;
use crate::process;
use crate::util::{self, now_ts, round_dec};
use chrono::{Local, NaiveDateTime, TimeZone};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};
use tokio::sync::Notify;

const CRASH_FAILS: i32 = 3;
const LOG_STALE_S: f64 = 10.0;
const POLL_FAST_S: u64 = 2;
const POLL_IDLE_S: u64 = 5;

#[derive(Clone, Debug)]
pub struct LaneState {
    pub state: String,
    pub since: f64,
    pub prev: String,
    pub detail: String,
    pub fails: i32,
    pub saw_up: bool,
}

impl Default for LaneState {
    fn default() -> Self {
        Self {
            state: "off".to_owned(),
            since: 0.0,
            prev: "off".to_owned(),
            detail: String::new(),
            fails: 0,
            saw_up: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Intent {
    pub action: String,
    pub model: Option<String>,
    pub since: f64,
}

#[derive(Clone, Debug)]
pub struct LaneCache {
    pub up: bool,
    pub model: Option<String>,
    pub toks: Option<f64>,
    pub state: String,
    pub since: f64,
    pub detail: String,
    pub log_tail: Vec<String>,
    pub loaded: Option<bool>,
    pub engine: Option<String>,
}

impl Default for LaneCache {
    fn default() -> Self {
        Self {
            up: false,
            model: None,
            toks: None,
            state: "off".to_owned(),
            since: 0.0,
            detail: String::new(),
            log_tail: Vec::new(),
            loaded: None,
            engine: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LastLane {
    pub model: Option<String>,
    pub ctx: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct CacheState {
    pub gpu: LaneCache,
    pub cpu: LaneCache,
    pub npu: LaneCache,
    pub stt: LaneCache,
    pub webui: bool,
    pub ram_free: Option<f64>,
    pub gpu_ram: Option<f64>,
    pub cpu_ram: Option<f64>,
    pub gpu_ws: Option<f64>,
    pub gpu_priv: Option<f64>,
    pub cpu_ws: Option<f64>,
    pub cpu_priv: Option<f64>,
    pub models: Vec<ModelCatalogEntry>,
    pub now: String,
}

#[derive(Clone, Debug, Default)]
pub struct NpuScan {
    pub offset: u64,
    pub loaded: bool,
}

pub struct RuntimeState {
    pub gpu: LaneState,
    pub cpu: LaneState,
    pub npu: LaneState,
    pub stt: LaneState,
    pub intent_gpu: Option<Intent>,
    pub intent_cpu: Option<Intent>,
    pub intent_npu: Option<Intent>,
    pub intent_stt: Option<Intent>,
    pub epoch_gpu: u64,
    pub epoch_cpu: u64,
    pub epoch_npu: u64,
    pub epoch_stt: u64,
    pub cache: CacheState,
    pub last_gpu: LastLane,
    pub last_cpu: LastLane,
    pub sync_gpu: Option<Value>,
    pub sync_cpu: Option<Value>,
    pub gpu_obs_hold_gb: Option<f64>,
    pub gpu_ram_before: Option<f64>,
    pub cpu_obs_hold_gb: Option<f64>,
    pub cpu_ram_before: Option<f64>,
    pub npu_scan: NpuScan,
    pub last_ram: f64,
    pub ram_free: Option<f64>,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self {
            gpu: LaneState::default(),
            cpu: LaneState::default(),
            npu: LaneState::default(),
            stt: LaneState::default(),
            intent_gpu: None,
            intent_cpu: None,
            intent_npu: None,
            intent_stt: None,
            epoch_gpu: 0,
            epoch_cpu: 0,
            epoch_npu: 0,
            epoch_stt: 0,
            cache: CacheState::default(),
            last_gpu: LastLane::default(),
            last_cpu: LastLane::default(),
            sync_gpu: None,
            sync_cpu: None,
            gpu_obs_hold_gb: None,
            gpu_ram_before: None,
            cpu_obs_hold_gb: None,
            cpu_ram_before: None,
            npu_scan: NpuScan::default(),
            last_ram: 0.0,
            ram_free: None,
        }
    }
}

pub struct Runtime {
    pub state: Mutex<RuntimeState>,
    pub wake: Notify,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            state: Mutex::new(RuntimeState::default()),
            wake: Notify::new(),
        }
    }
}

fn set_state(
    lane: &mut LaneState,
    new_state: &str,
    detail: &str,
    now: f64,
) -> (String, f64, String) {
    if lane.state != new_state {
        lane.prev = lane.state.clone();
        lane.state = new_state.to_owned();
        lane.since = now;
    }
    lane.detail = detail.to_owned();
    (lane.state.clone(), lane.since, lane.detail.clone())
}

fn derive_lane(
    lane: &mut LaneState,
    intent: &mut Option<Intent>,
    up: bool,
    busy: bool,
    log_mtime: f64,
    now: f64,
    proc_alive: Option<bool>,
) -> (String, f64, String) {
    let prev = lane.state.clone();
    let log_fresh = (now - log_mtime) < LOG_STALE_S;
    if up {
        lane.fails = 0;
        lane.saw_up = true;
        let action = intent.as_ref().map(|current| current.action.clone());
        if let Some(action) = action {
            if action == "start" || action == "restart" {
                *intent = None;
            } else if action == "stop" {
                return set_state(lane, "stopping", "stopping…", now);
            }
        }
        return set_state(
            lane,
            if busy { "busy" } else { "ready" },
            if busy { "serving" } else { "idle" },
            now,
        );
    }
    let intent_action = intent
        .as_ref()
        .map(|current| (current.action.clone(), current.since));
    if let Some((action, since)) = intent_action {
        if (action == "start" || action == "restart") && (now - since) < 60.0 {
            return set_state(lane, "starting", "launching…", now);
        }
        if action == "stop" {
            *intent = None;
            return set_state(lane, "off", "stopped", now);
        }
    }
    if proc_alive == Some(true) || (lane.saw_up && log_fresh) {
        lane.fails = 0;
        return set_state(lane, "busy", "busy · health slow", now);
    }
    lane.fails += 1;
    if lane.fails >= CRASH_FAILS {
        if lane.saw_up {
            *intent = None;
            return set_state(lane, "crashed", "process died — restart", now);
        }
        lane.fails = 0;
        lane.saw_up = false;
        return set_state(lane, "off", "stopped", now);
    }
    if matches!(prev.as_str(), "ready" | "busy" | "stopping" | "starting") {
        if intent.is_none() && !lane.saw_up && !log_fresh {
            return set_state(lane, "off", "stopped", now);
        }
        return set_state(lane, &prev, "unreachable…", now);
    }
    set_state(lane, "off", "stopped", now)
}

fn log_info(path: &Path) -> (u64, f64) {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            (meta.len(), mtime)
        }
        Err(_) => (0, 0.0),
    }
}

fn read_head(path: &Path, max_bytes: u64) -> Vec<String> {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut buf = vec![0u8; max_bytes as usize];
    let n = file.read(&mut buf).unwrap_or(0);
    buf.truncate(n);
    String::from_utf8_lossy(&buf)
        .lines()
        .map(str::to_owned)
        .collect()
}

fn tg_toks(log: &Path) -> Option<f64> {
    for line in util::read_tail(log, 65536).iter().rev() {
        if let Some(pos) = line.find("tg = ") {
            let rest = &line[pos + 5..];
            let token = rest.split_whitespace().next()?;
            if let Ok(value) = token.parse::<f64>() {
                return Some(value);
            }
        }
    }
    None
}

fn ctx_from_log(log: &Path) -> Option<i64> {
    for line in read_head(log, 262_144) {
        if let Some(pos) = line.find("n_ctx_slot = ") {
            let rest = &line[pos + "n_ctx_slot = ".len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                return digits.parse().ok();
            }
        }
    }
    None
}

fn npu_loaded(cfg: &Config, scan: &mut NpuScan) -> bool {
    let (size, _) = log_info(&cfg.npu_log());
    if size < scan.offset {
        scan.offset = 0;
        scan.loaded = false;
    }
    if scan.loaded || size == scan.offset {
        scan.offset = size;
        return scan.loaded;
    }
    let start = scan.offset.max(size.saturating_sub(4_000_000));
    let mut buf = vec![0u8; (size - start) as usize];
    if let Ok(mut file) = std::fs::File::open(cfg.npu_log()) {
        use std::io::{Read, Seek, SeekFrom};
        if file.seek(SeekFrom::Start(start)).is_ok()
            && let Ok(n) = file.read(&mut buf)
        {
            buf.truncate(n);
            let chunk = String::from_utf8_lossy(&buf);
            if chunk
                .lines()
                .any(|line| line.contains("POST") && line.contains("chat/completions"))
            {
                scan.loaded = true;
            }
        }
    }
    scan.offset = size;
    scan.loaded
}

fn parse_gin_duration(text: &str) -> Option<f64> {
    let text = text.trim();
    let (number, multiplier) = if let Some(v) = text.strip_suffix("ms") {
        (v, 1e-3)
    } else if let Some(v) = text.strip_suffix("µs") {
        (v, 1e-6)
    } else if let Some(v) = text.strip_suffix("us") {
        (v, 1e-6)
    } else if let Some(v) = text.strip_suffix("ns") {
        (v, 1e-9)
    } else if let Some(v) = text.strip_suffix('s') {
        (v, 1.0)
    } else {
        (text, 1.0)
    };
    number.parse::<f64>().ok().map(|v| v * multiplier)
}

fn npu_busy(cfg: &Config, now_ts: f64) -> bool {
    let lines = util::read_tail(&cfg.npu_log(), 65536);
    let tail = &lines[lines.len().saturating_sub(200)..];
    for line in tail.iter().rev() {
        let Some(pos) = line.find("[GIN] ") else {
            continue;
        };
        let parts: Vec<&str> = line[pos + 6..].split('|').map(str::trim).collect();
        if parts.len() < 5 {
            continue;
        }
        let Ok(naive) = NaiveDateTime::parse_from_str(parts[0], "%Y/%m/%d - %H:%M:%S") else {
            continue;
        };
        let Some(ts) = Local.from_local_datetime(&naive).single() else {
            continue;
        };
        if now_ts - ts.timestamp() as f64 > 60.0 {
            return false;
        }
        let Some(dur) = parse_gin_duration(parts[2]) else {
            continue;
        };
        if parts
            .last()
            .is_some_and(|rest| rest.contains("chat/completions"))
            || dur > 1.5
        {
            return true;
        }
    }
    false
}

pub async fn loaded_model(http: &reqwest::Client, gateway: &str, port: u16) -> Option<String> {
    let url = format!("http://{gateway}:{port}/v1/models");
    let response = tokio::time::timeout(Duration::from_secs(3), http.get(url).send())
        .await
        .ok()?
        .ok()?;
    if response.status() != reqwest::StatusCode::OK {
        return None;
    }
    let value: Value = response.json().await.ok()?;
    value
        .pointer("/data/0/id")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Exact GGUF filename from llama-server `/props` (disambiguates shared aliases).
pub async fn loaded_model_file_name(
    http: &reqwest::Client,
    gateway: &str,
    port: u16,
) -> Option<String> {
    let url = format!("http://{gateway}:{port}/props");
    let response = tokio::time::timeout(Duration::from_secs(3), http.get(url).send())
        .await
        .ok()?
        .ok()?;
    if response.status() != reqwest::StatusCode::OK {
        return None;
    }
    let value: Value = response.json().await.ok()?;
    let path = value.get("model_path").and_then(Value::as_str)?;
    path.rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

pub async fn gpu_loaded_model(state: &AppState) -> Option<String> {
    loaded_model(&state.http, &util::gateway_ip(), state.cfg.gpu_port).await
}

pub async fn cpu_loaded_model(state: &AppState) -> Option<String> {
    loaded_model(&state.http, &util::gateway_ip(), state.cfg.cpu_port).await
}

pub async fn decide_up(cfg: &Config) -> bool {
    util::probe_tcp(&util::gateway_ip(), cfg.decide_port, Duration::from_secs(1)).await
}

pub async fn stt_up(state: &AppState) -> bool {
    process::stt_engine(&state.cfg, &util::gateway_ip())
        .await
        .is_some()
}

pub async fn npu_up(state: &AppState) -> bool {
    util::probe_http(
        &state.http,
        &format!(
            "http://{}:{}/v1/models",
            util::gateway_ip(),
            state.cfg.npu_port
        ),
        Duration::from_secs(2),
    )
    .await
}

fn record_sync(rs: &mut RuntimeState, lane: &str, ctx: i64, result: (bool, Option<String>)) {
    let value = json!({
        "ok": result.0,
        "error": result.1,
        "ctx": ctx,
        "at": now_ts(),
    });
    match lane {
        "gpu" => rs.sync_gpu = Some(value),
        "cpu" => rs.sync_cpu = Some(value),
        _ => {}
    }
}

fn bump_action(state: &AppState, which: &str) -> u64 {
    let mut rs = state.runtime.state.lock().unwrap();
    let epoch = match which {
        "gpu" => {
            rs.epoch_gpu += 1;
            rs.gpu.saw_up = false;
            rs.epoch_gpu
        }
        "cpu" => {
            rs.epoch_cpu += 1;
            rs.cpu.saw_up = false;
            rs.epoch_cpu
        }
        "npu" => {
            rs.epoch_npu += 1;
            rs.npu.saw_up = false;
            rs.epoch_npu
        }
        _ => {
            rs.epoch_stt += 1;
            rs.stt.saw_up = false;
            rs.epoch_stt
        }
    };
    state.runtime.wake.notify_one();
    epoch
}

fn current_epoch(state: &AppState, which: &str) -> u64 {
    let rs = state.runtime.state.lock().unwrap();
    match which {
        "gpu" => rs.epoch_gpu,
        "cpu" => rs.epoch_cpu,
        "npu" => rs.epoch_npu,
        _ => rs.epoch_stt,
    }
}

pub fn spawn_poller(state: AppState) {
    tokio::spawn(async move {
        poller_loop(state).await;
    });
}

pub async fn poller_loop(state: AppState) {
    let mut gpu_mem: Option<(f64, f64)> = None;
    let mut cpu_mem: Option<(f64, f64)> = None;
    loop {
        let steady = poll_once(&state, &mut gpu_mem, &mut cpu_mem).await;
        let delay = Duration::from_secs(if steady { POLL_IDLE_S } else { POLL_FAST_S });
        tokio::select! {
            _ = tokio::time::sleep(delay) => {}
            _ = state.runtime.wake.notified() => {}
        }
    }
}

async fn poll_once(
    state: &AppState,
    gpu_mem: &mut Option<(f64, f64)>,
    cpu_mem: &mut Option<(f64, f64)>,
) -> bool {
    let cfg = &state.cfg;
    let gateway = util::gateway_ip();
    let now = now_ts();
    let procs = process::procs_alive(cfg, &["geniex.exe", "whisper-server.exe"]).await;
    let mut nproc = procs.get("geniex.exe").copied().flatten();
    let mut sproc = procs.get("whisper-server.exe").copied().flatten();

    let gup = util::probe_http(
        &state.http,
        &format!("http://{gateway}:{}/health", cfg.gpu_port),
        Duration::from_secs(3),
    )
    .await;
    let cup = util::probe_http(
        &state.http,
        &format!("http://{gateway}:{}/health", cfg.cpu_port),
        Duration::from_secs(3),
    )
    .await;
    let nup = if nproc != Some(false) {
        util::probe_http(
            &state.http,
            &format!("http://{gateway}:{}/v1/models", cfg.npu_port),
            Duration::from_secs(3),
        )
        .await
    } else {
        false
    };
    if nproc == Some(true) && !nup {
        nproc = Some(!process::npu_pids(cfg).await.is_empty());
    }
    let wup = util::probe_http(
        &state.http,
        &format!("http://127.0.0.1:{}/health", cfg.webui_port),
        Duration::from_secs(3),
    )
    .await;
    let engine = process::stt_engine(cfg, &gateway).await;
    let stup = engine.is_some();
    if stup {
        sproc = Some(true);
    }

    let gproc = if !gup {
        Some(
            !process::port_pids(cfg, cfg.gpu_port, Some("llama-server.exe"))
                .await
                .is_empty(),
        )
    } else {
        None
    };
    let cproc = if !cup {
        Some(
            !process::port_pids(cfg, cfg.cpu_port, Some("llama-server.exe"))
                .await
                .is_empty(),
        )
    } else {
        None
    };
    let (gsize, gmtime) = log_info(&cfg.gpu_log());
    let (csize, cmtime) = log_info(&cfg.cpu_log());
    let _ = (gsize, csize);
    let gmodel = if gup {
        loaded_model(&state.http, &gateway, cfg.gpu_port).await
    } else {
        None
    };
    let cmodel = if cup {
        loaded_model(&state.http, &gateway, cfg.cpu_port).await
    } else {
        None
    };
    let gfile = if gup {
        loaded_model_file_name(&state.http, &gateway, cfg.gpu_port).await
    } else {
        None
    };
    let cfile = if cup {
        loaded_model_file_name(&state.http, &gateway, cfg.cpu_port).await
    } else {
        None
    };
    let gtoks = if gup { tg_toks(&cfg.gpu_log()) } else { None };
    let ctoks = if cup { tg_toks(&cfg.cpu_log()) } else { None };
    let (nsize, nmtime) = log_info(&cfg.npu_log());
    let _ = nsize;
    let nbusy = if nup { npu_busy(cfg, now) } else { false };
    let stt_log = if engine == Some("npu") {
        cfg.npu_stt_log()
    } else {
        cfg.stt_log()
    };
    let (_ssize, smtime) = log_info(&stt_log);
    let sbusy = stup && (now - smtime) < 3.0;

    let ram_due = now - state.runtime.state.lock().unwrap().last_ram > 30.0;
    let mut new_ram_free = None;
    if ram_due {
        if let Some(ram) = process::free_ram_gb(cfg).await {
            new_ram_free = Some(ram);
        }
        *cpu_mem = if cup {
            process::lane_mem_gb(cfg, cfg.cpu_port).await
        } else {
            None
        };
        *gpu_mem = if gup {
            process::lane_mem_gb(cfg, cfg.gpu_port).await
        } else {
            None
        };
    }

    let mut gsync: Option<(String, i64, (bool, Option<String>))> = None;
    let mut csync: Option<(String, i64, (bool, Option<String>))> = None;
    let steady;
    {
        let mut guard = state.runtime.state.lock().unwrap();
        let rs = &mut *guard;
        let mut nloaded = false;
        if nup {
            nloaded = npu_loaded(cfg, &mut rs.npu_scan);
        }
        if gup && gmodel.is_some() && rs.last_gpu.model.is_none() {
            let gmodel = gmodel.clone().unwrap();
            let fname = gfile.clone().or_else(|| {
                catalog::find_model_file(&cfg.models_dir(), &gmodel)
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            });
            rs.last_gpu.model = fname.clone();
            let gctx = ctx_from_log(&cfg.gpu_log());
            let fallback = catalog::default_ctx(fname.as_deref().unwrap_or("")) as i64;
            rs.last_gpu.ctx = Some(gctx.unwrap_or(fallback));
            if let Some(ctx) = gctx {
                let result = process::sync_opencode_ctx(cfg, &gmodel, ctx);
                gsync = Some((gmodel, ctx, result));
            }
        }
        if cup && cmodel.is_some() && rs.last_cpu.model.is_none() {
            let cmodel = cmodel.clone().unwrap();
            let fname = cfile.clone().or_else(|| {
                catalog::find_model_file(&cfg.models_dir(), &cmodel)
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            });
            rs.last_cpu.model = fname.clone();
            let cctx = ctx_from_log(&cfg.cpu_log());
            let fallback = catalog::default_ctx(fname.as_deref().unwrap_or("")) as i64;
            rs.last_cpu.ctx = Some(cctx.unwrap_or(fallback));
            if let Some(ctx) = cctx {
                let result = process::sync_opencode_ctx(cfg, &cmodel, ctx);
                csync = Some((cmodel, ctx, result));
            }
        }
        if let Some((alias, ctx, result)) = gsync.take() {
            let _ = alias;
            record_sync(rs, "gpu", ctx, result);
        }
        if let Some((alias, ctx, result)) = csync.take() {
            let _ = alias;
            record_sync(rs, "cpu", ctx, result);
        }

        let gbusy = gup && (now - gmtime) < 3.0;
        let (gstate, gsince, gdetail) = derive_lane(
            &mut rs.gpu,
            &mut rs.intent_gpu,
            gup,
            gbusy,
            gmtime,
            now,
            gproc,
        );
        let cbusy = cup && (now - cmtime) < 3.0;
        let (cstate, csince, cdetail) = derive_lane(
            &mut rs.cpu,
            &mut rs.intent_cpu,
            cup,
            cbusy,
            cmtime,
            now,
            cproc,
        );
        let (nstate, nsince, ndetail) = derive_lane(
            &mut rs.npu,
            &mut rs.intent_npu,
            nup,
            nbusy,
            nmtime,
            now,
            nproc,
        );
        let (sstate, ssince, sdetail) = derive_lane(
            &mut rs.stt,
            &mut rs.intent_stt,
            stup,
            sbusy,
            smtime,
            now,
            sproc,
        );

        if ram_due {
            rs.last_ram = now;
            if let Some(ram) = new_ram_free {
                rs.ram_free = Some(ram);
            }
            let ram_free = rs.ram_free;
            if gup
                && rs.gpu_obs_hold_gb.is_none()
                && let (Some(before), Some(ram)) = (rs.gpu_ram_before, ram_free)
            {
                let delta = before - ram;
                if delta > 0.3 {
                    rs.gpu_obs_hold_gb = Some(round_dec(delta, 1));
                }
                rs.gpu_ram_before = None;
            } else if !gup {
                rs.gpu_obs_hold_gb = None;
            }
            if cup
                && rs.cpu_obs_hold_gb.is_none()
                && let (Some(before), Some(ram)) = (rs.cpu_ram_before, ram_free)
            {
                let delta = before - ram;
                if delta > 0.3 {
                    rs.cpu_obs_hold_gb = Some(round_dec(delta, 1));
                }
                rs.cpu_ram_before = None;
            } else if !cup {
                rs.cpu_obs_hold_gb = None;
            }
        }
        let ram_free = rs.ram_free;
        let est_gpu = if gup {
            rs.last_gpu.model.as_deref().and_then(|m| {
                rs.last_gpu
                    .ctx
                    .and_then(|c| estimate::gpu_ram_need(&cfg.models_dir(), m, c))
            })
        } else {
            None
        };
        let est_cpu = if cup {
            rs.last_cpu.model.as_deref().and_then(|m| {
                rs.last_cpu
                    .ctx
                    .and_then(|c| estimate::cpu_ram_need(&cfg.models_dir(), m, c))
            })
        } else {
            None
        };
        let gpu_ram = if gup {
            gpu_mem
                .map(|m| m.1)
                .or(rs.gpu_obs_hold_gb)
                .or(est_gpu)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let cpu_ram = if cup {
            cpu_mem
                .map(|m| m.1)
                .or(rs.cpu_obs_hold_gb)
                .or(est_cpu)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let models = catalog::download_state(&cfg.models_dir());
        rs.cache = CacheState {
            gpu: LaneCache {
                up: gup,
                model: gmodel,
                toks: gtoks,
                state: gstate.clone(),
                since: gsince,
                detail: gdetail.clone(),
                log_tail: util::read_tail(&cfg.gpu_log(), 65536)
                    .into_iter()
                    .rev()
                    .take(8)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect(),
                loaded: None,
                engine: None,
            },
            cpu: LaneCache {
                up: cup,
                model: cmodel,
                toks: ctoks,
                state: cstate.clone(),
                since: csince,
                detail: cdetail.clone(),
                log_tail: util::read_tail(&cfg.cpu_log(), 65536)
                    .into_iter()
                    .rev()
                    .take(8)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect(),
                loaded: None,
                engine: None,
            },
            npu: LaneCache {
                up: nup,
                model: None,
                toks: None,
                state: nstate.clone(),
                since: nsince,
                detail: ndetail.clone(),
                log_tail: util::read_tail(&cfg.npu_log(), 65536)
                    .into_iter()
                    .rev()
                    .take(8)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect(),
                loaded: Some(nloaded),
                engine: None,
            },
            stt: LaneCache {
                up: stup,
                model: None,
                toks: None,
                state: sstate.clone(),
                since: ssince,
                detail: sdetail.clone(),
                log_tail: util::read_tail(&stt_log, 65536)
                    .into_iter()
                    .rev()
                    .take(8)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect(),
                loaded: None,
                engine: engine.map(str::to_owned),
            },
            webui: wup,
            ram_free,
            gpu_ram: Some(gpu_ram),
            cpu_ram: Some(cpu_ram),
            gpu_ws: if gup { gpu_mem.map(|m| m.0) } else { None },
            gpu_priv: if gup { gpu_mem.map(|m| m.1) } else { None },
            cpu_ws: if cup { cpu_mem.map(|m| m.0) } else { None },
            cpu_priv: if cup { cpu_mem.map(|m| m.1) } else { None },
            models,
            now: Local::now().format("%H:%M:%S").to_string(),
        };
        steady = rs.intent_gpu.is_none()
            && rs.intent_cpu.is_none()
            && rs.intent_npu.is_none()
            && rs.intent_stt.is_none()
            && matches!(gstate.as_str(), "ready" | "off")
            && matches!(cstate.as_str(), "ready" | "off")
            && matches!(nstate.as_str(), "ready" | "off")
            && matches!(sstate.as_str(), "ready" | "off");
    }
    steady
}

// ---------------------------------------------------------------- lifecycle

fn ensure_complete_and_ctx(
    cfg: &Config,
    model: &str,
    ctx: Option<i64>,
) -> Result<(String, i64), ApiError> {
    let path = catalog::model_path(&cfg.models_dir(), model)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| model.to_owned());
    catalog::check_complete(&cfg.models_dir(), &name)?;
    let ctx = catalog::safe_ctx(ctx.unwrap_or(catalog::default_ctx(&name) as i64))?;
    Ok((name, ctx))
}

fn write_gpu_launcher(
    cfg: &Config,
    model_file: &str,
    ctx: i64,
    alias: &str,
) -> (PathBuf, String, String) {
    let bat = cfg
        .win_script("hidden.vbs")
        .parent()
        .unwrap_or(&cfg.win_root)
        .join("panel_gpu_launcher.bat");
    let spec = process::spec_args(cfg, model_file, "gpu");
    let margs = process::model_args(cfg, model_file);
    let opencl_bin = cfg.to_win(&cfg.win_root.join("pkg-opencl").join("bin"));
    let model_path = cfg.to_win(&cfg.models_dir().join(model_file));
    let log_path = cfg.to_win(&cfg.gpu_log());
    let content = format!(
        "@echo off\r\nset PATH={opencl_bin};%PATH%\r\nllama-server -m \"{model_path}\" --alias {alias} -ngl 99 -c {ctx} -fa on -t 4 {spec} {margs} --host 0.0.0.0 --port {} --no-webui > \"{log_path}\" 2>&1\r\n",
        cfg.gpu_port
    );
    (bat, content, alias.to_owned())
}

fn write_cpu_launcher(cfg: &Config, model_file: &str, ctx: i64, alias: &str) -> (PathBuf, String) {
    let bat = cfg
        .win_script("hidden.vbs")
        .parent()
        .unwrap_or(&cfg.win_root)
        .join("panel_cpu_launcher.bat");
    let spec = process::spec_args(cfg, model_file, "cpu");
    let margs = process::model_args(cfg, model_file);
    let bin = cfg.to_win(&cfg.cpu_bin_path());
    let model_path = cfg.to_win(&cfg.models_dir().join(model_file));
    let log_path = cfg.to_win(&cfg.cpu_log());
    let tuning = estimate::cpu_tuning(model_file);
    let content = format!(
        "@echo off\r\n\"{bin}\" -m \"{model_path}\" --alias {alias} -c {ctx} {tuning} {spec} {margs} --host 0.0.0.0 --port {} > \"{log_path}\" 2>&1\r\n",
        cfg.cpu_port
    );
    (bat, content)
}

async fn stop_other_lane(state: &AppState, other: &str, other_port: u16) {
    let cfg = &state.cfg;
    let gateway = util::gateway_ip();
    let other_up = util::probe_http(
        &state.http,
        &format!("http://{gateway}:{other_port}/health"),
        Duration::from_secs(2),
    )
    .await;
    if other_up || !process::port_pids(cfg, other_port, None).await.is_empty() {
        {
            let mut rs = state.runtime.state.lock().unwrap();
            let intent = Some(Intent {
                action: "stop".to_owned(),
                model: None,
                since: now_ts(),
            });
            if other == "gpu" {
                rs.intent_gpu = intent;
            } else {
                rs.intent_cpu = intent;
            }
        }
        let _ = bump_action(state, other);
        process::port_kill_sync(cfg, other_port, 15).await;
    }
}

fn spawn_gpu_start(state: AppState, model_file: String, ctx: i64, alias: String, epoch: u64) {
    tokio::spawn(async move {
        let cfg = state.cfg.clone();
        stop_other_lane(&state, "cpu", cfg.cpu_port).await;
        let gup = util::probe_http(
            &state.http,
            &format!("http://{}:{}/health", util::gateway_ip(), cfg.gpu_port),
            Duration::from_secs(2),
        )
        .await;
        if gup
            || !process::port_pids(&cfg, cfg.gpu_port, None)
                .await
                .is_empty()
        {
            process::port_kill_sync(&cfg, cfg.gpu_port, 15).await;
        }
        if current_epoch(&state, "gpu") != epoch {
            return;
        }
        let (bat, content, alias) = write_gpu_launcher(&cfg, &model_file, ctx, &alias);
        if let Err(e) = std::fs::write(&bat, content) {
            eprintln!("gpu start failed: {e}");
            return;
        }
        let result = process::sync_opencode_ctx(&cfg, &alias, ctx);
        {
            let mut rs = state.runtime.state.lock().unwrap();
            record_sync(&mut rs, "gpu", ctx, result);
        }
        process::launch_hidden(&cfg, &bat);
    });
}

fn spawn_cpu_start(state: AppState, model_file: String, ctx: i64, alias: String, epoch: u64) {
    tokio::spawn(async move {
        let cfg = state.cfg.clone();
        stop_other_lane(&state, "gpu", cfg.gpu_port).await;
        let cup = util::probe_http(
            &state.http,
            &format!("http://{}:{}/health", util::gateway_ip(), cfg.cpu_port),
            Duration::from_secs(2),
        )
        .await;
        if cup
            || !process::port_pids(&cfg, cfg.cpu_port, None)
                .await
                .is_empty()
        {
            process::port_kill_sync(&cfg, cfg.cpu_port, 15).await;
        }
        if current_epoch(&state, "cpu") != epoch {
            return;
        }
        let (bat, content) = write_cpu_launcher(&cfg, &model_file, ctx, &alias);
        if let Err(e) = std::fs::write(&bat, content) {
            eprintln!("cpu start failed: {e}");
            return;
        }
        let result = process::sync_opencode_ctx(&cfg, &alias, ctx);
        {
            let mut rs = state.runtime.state.lock().unwrap();
            record_sync(&mut rs, "cpu", ctx, result);
        }
        process::launch_hidden(&cfg, &bat);
    });
}

pub async fn gpu_start(
    state: &AppState,
    model: &str,
    ctx: Option<i64>,
    alias: &str,
) -> Result<Value, ApiError> {
    let (name, ctx) = ensure_complete_and_ctx(&state.cfg, model, ctx)?;
    let alias = catalog::safe_alias(alias, &name)?;
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_gpu = Some(Intent {
            action: "start".to_owned(),
            model: Some(name.clone()),
            since: now_ts(),
        });
        rs.last_gpu.model = Some(name.clone());
        rs.last_gpu.ctx = Some(ctx);
        rs.gpu_ram_before = rs.cache.ram_free;
        rs.gpu_obs_hold_gb = None;
    }
    let epoch = bump_action(state, "gpu");
    spawn_gpu_start(state.clone(), name.clone(), ctx, alias.clone(), epoch);
    Ok(json!({"ok": true, "model": name, "alias": alias, "ctx": ctx}))
}

pub async fn cpu_start(
    state: &AppState,
    model: &str,
    ctx: Option<i64>,
    alias: &str,
) -> Result<Value, ApiError> {
    let (name, ctx) = ensure_complete_and_ctx(&state.cfg, model, ctx)?;
    let alias = catalog::safe_alias(alias, &name)?;
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_cpu = Some(Intent {
            action: "start".to_owned(),
            model: Some(name.clone()),
            since: now_ts(),
        });
        rs.last_cpu.model = Some(name.clone());
        rs.last_cpu.ctx = Some(ctx);
        rs.cpu_ram_before = rs.cache.ram_free;
        rs.cpu_obs_hold_gb = None;
    }
    let epoch = bump_action(state, "cpu");
    spawn_cpu_start(state.clone(), name.clone(), ctx, alias.clone(), epoch);
    Ok(json!({"ok": true, "model": name, "alias": alias, "ctx": ctx}))
}

pub async fn gpu_stop(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_gpu = Some(Intent {
            action: "stop".to_owned(),
            model: None,
            since: now_ts(),
        });
        rs.gpu_obs_hold_gb = None;
    }
    bump_action(state, "gpu");
    process::port_kill_async(state.cfg.as_ref().clone(), state.cfg.gpu_port).await;
    Ok(json!({"ok": true}))
}

pub async fn cpu_stop(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_cpu = Some(Intent {
            action: "stop".to_owned(),
            model: None,
            since: now_ts(),
        });
        rs.cpu_obs_hold_gb = None;
    }
    bump_action(state, "cpu");
    process::port_kill_async(state.cfg.as_ref().clone(), state.cfg.cpu_port).await;
    Ok(json!({"ok": true}))
}

pub async fn gpu_restart(
    state: &AppState,
    model: &str,
    ctx: Option<i64>,
    alias: &str,
) -> Result<Value, ApiError> {
    let (name, ctx) = {
        let last = state.runtime.state.lock().unwrap().last_gpu.clone();
        let path = if model.is_empty() {
            let gateway = util::gateway_ip();
            let exact = loaded_model_file_name(&state.http, &gateway, state.cfg.gpu_port).await;
            let loaded = gpu_loaded_model(state)
                .await
                .or_else(|| last.model.clone())
                .ok_or_else(|| ApiError::new(400, "no model loaded and none given"))?;
            exact
                .and_then(|name| catalog::model_path(&state.cfg.models_dir(), &name).ok())
                .or_else(|| catalog::find_model_file(&state.cfg.models_dir(), &loaded))
                .or_else(|| {
                    catalog::find_model_file(&state.cfg.models_dir(), &format!("{loaded}.gguf"))
                })
                .ok_or_else(|| ApiError::new(400, "no model loaded and none given"))?
        } else {
            catalog::model_path(&state.cfg.models_dir(), model)?
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        catalog::check_complete(&state.cfg.models_dir(), &name)?;
        let default_ctx = last.ctx.unwrap_or(catalog::default_ctx(&name) as i64);
        let ctx = catalog::safe_ctx(ctx.unwrap_or(default_ctx))?;
        (name, ctx)
    };
    let alias = catalog::safe_alias(alias, &name)?;
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_gpu = Some(Intent {
            action: "restart".to_owned(),
            model: Some(name.clone()),
            since: now_ts(),
        });
        rs.last_gpu.model = Some(name.clone());
        rs.last_gpu.ctx = Some(ctx);
        rs.gpu_ram_before = rs.cache.ram_free;
        rs.gpu_obs_hold_gb = None;
    }
    let epoch = bump_action(state, "gpu");
    spawn_gpu_start(state.clone(), name.clone(), ctx, alias.clone(), epoch);
    Ok(json!({"ok": true, "model": name, "alias": alias, "ctx": ctx}))
}

pub async fn cpu_restart(
    state: &AppState,
    model: &str,
    ctx: Option<i64>,
    alias: &str,
) -> Result<Value, ApiError> {
    let (name, ctx) = {
        let last = state.runtime.state.lock().unwrap().last_cpu.clone();
        let path = if model.is_empty() {
            let gateway = util::gateway_ip();
            let exact = loaded_model_file_name(&state.http, &gateway, state.cfg.cpu_port).await;
            let loaded = cpu_loaded_model(state)
                .await
                .or_else(|| last.model.clone())
                .ok_or_else(|| ApiError::new(400, "no model loaded and none given"))?;
            exact
                .and_then(|name| catalog::model_path(&state.cfg.models_dir(), &name).ok())
                .or_else(|| catalog::find_model_file(&state.cfg.models_dir(), &loaded))
                .or_else(|| {
                    catalog::find_model_file(&state.cfg.models_dir(), &format!("{loaded}.gguf"))
                })
                .ok_or_else(|| ApiError::new(400, "no model loaded and none given"))?
        } else {
            catalog::model_path(&state.cfg.models_dir(), model)?
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        catalog::check_complete(&state.cfg.models_dir(), &name)?;
        let default_ctx = last.ctx.unwrap_or(catalog::default_ctx(&name) as i64);
        let ctx = catalog::safe_ctx(ctx.unwrap_or(default_ctx))?;
        (name, ctx)
    };
    let alias = catalog::safe_alias(alias, &name)?;
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_cpu = Some(Intent {
            action: "restart".to_owned(),
            model: Some(name.clone()),
            since: now_ts(),
        });
        rs.last_cpu.model = Some(name.clone());
        rs.last_cpu.ctx = Some(ctx);
        rs.cpu_ram_before = rs.cache.ram_free;
        rs.cpu_obs_hold_gb = None;
    }
    let epoch = bump_action(state, "cpu");
    spawn_cpu_start(state.clone(), name.clone(), ctx, alias.clone(), epoch);
    Ok(json!({"ok": true, "model": name, "alias": alias, "ctx": ctx}))
}

fn launch_stt(cfg: &Config) {
    let npu = cfg.npu_stt_dir().join("serve_npu.bat");
    let script = if npu.exists() {
        npu
    } else {
        cfg.stt_scripts().join("serve_stt.bat")
    };
    process::launch_bat(cfg, &script);
}

pub async fn decide_start(state: &AppState) -> Result<Value, ApiError> {
    if decide_up(&state.cfg).await {
        return Ok(json!({"ok": true, "already": true}));
    }
    let cfg = state.cfg.clone();
    let script = cfg.win_script("serve_decide.bat");
    tokio::spawn(async move {
        process::launch_bat(&cfg, &script);
    });
    Ok(json!({"ok": true, "already": false}))
}

pub async fn npu_start(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_npu = Some(Intent {
            action: "start".to_owned(),
            model: None,
            since: now_ts(),
        });
    }
    bump_action(state, "npu");
    if !npu_up(state).await {
        let cfg = state.cfg.clone();
        let script = cfg.win_script("serve_npu.bat");
        tokio::spawn(async move {
            process::launch_bat(&cfg, &script);
        });
    }
    Ok(json!({"ok": true}))
}

pub async fn npu_stop(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_npu = Some(Intent {
            action: "stop".to_owned(),
            model: None,
            since: now_ts(),
        });
    }
    bump_action(state, "npu");
    process::npu_kill_async(state.cfg.as_ref().clone()).await;
    Ok(json!({"ok": true}))
}

pub async fn npu_restart(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_npu = Some(Intent {
            action: "restart".to_owned(),
            model: None,
            since: now_ts(),
        });
    }
    let epoch = bump_action(state, "npu");
    let state_clone = state.clone();
    tokio::spawn(async move {
        let cfg = state_clone.cfg.clone();
        process::npu_down_wait(&cfg, 15).await;
        if current_epoch(&state_clone, "npu") != epoch {
            return;
        }
        let script = cfg.win_script("serve_npu.bat");
        process::launch_bat(&cfg, &script);
    });
    Ok(json!({"ok": true}))
}

pub async fn stt_start(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_stt = Some(Intent {
            action: "start".to_owned(),
            model: None,
            since: now_ts(),
        });
    }
    bump_action(state, "stt");
    if !stt_up(state).await {
        let cfg = state.cfg.clone();
        tokio::spawn(async move {
            launch_stt(&cfg);
        });
    }
    Ok(json!({"ok": true}))
}

pub async fn stt_stop(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_stt = Some(Intent {
            action: "stop".to_owned(),
            model: None,
            since: now_ts(),
        });
    }
    bump_action(state, "stt");
    process::taskkill_async(state.cfg.as_ref().clone(), "whisper-server.exe").await;
    let cfg = state.cfg.clone();
    let script = cfg.npu_stt_dir().join("stop_npu.ps1");
    tokio::spawn(async move {
        process::launch_powershell_file(&cfg, &script, None).await;
    });
    Ok(json!({"ok": true}))
}

pub async fn stt_restart(state: &AppState) -> Result<Value, ApiError> {
    {
        let mut rs = state.runtime.state.lock().unwrap();
        rs.intent_stt = Some(Intent {
            action: "restart".to_owned(),
            model: None,
            since: now_ts(),
        });
    }
    let epoch = bump_action(state, "stt");
    let state_clone = state.clone();
    tokio::spawn(async move {
        let cfg = state_clone.cfg.clone();
        process::down_wait(&cfg, "whisper-server.exe", 15).await;
        let script = cfg.npu_stt_dir().join("stop_npu.ps1");
        process::launch_powershell_file(&cfg, &script, Some(Duration::from_secs(60))).await;
        if current_epoch(&state_clone, "stt") != epoch {
            return;
        }
        launch_stt(&cfg);
    });
    Ok(json!({"ok": true}))
}

pub async fn model_delete(state: &AppState, model: &str) -> Result<Value, ApiError> {
    let cfg = &state.cfg;
    let file = catalog::model_path(&cfg.models_dir(), model)?;
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = Path::new(&name)
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let gateway = util::gateway_ip();
    let gpu_up = util::probe_http(
        &state.http,
        &format!("http://{gateway}:{}/health", cfg.gpu_port),
        Duration::from_secs(2),
    )
    .await;
    let cpu_up = util::probe_http(
        &state.http,
        &format!("http://{gateway}:{}/health", cfg.cpu_port),
        Duration::from_secs(2),
    )
    .await;
    if gpu_up || cpu_up {
        let loaded = if gpu_up {
            loaded_model(&state.http, &gateway, cfg.gpu_port).await
        } else {
            loaded_model(&state.http, &gateway, cfg.cpu_port).await
        };
        let Some(loaded) = loaded else {
            return Err(ApiError::new(
                409,
                "a llama server is up but loaded model is unknown — stop it first",
            ));
        };
        if loaded == name
            || loaded == stem
            || stem.starts_with(&loaded)
            || name.starts_with(&loaded)
            || loaded.starts_with(&stem)
        {
            return Err(ApiError::new(
                409,
                "model is currently loaded — stop its server first",
            ));
        }
    }
    for rel in catalog::model_related_files(&cfg.models_dir(), &name) {
        if rel.is_file()
            && let Err(e) = std::fs::remove_file(&rel)
        {
            return Err(ApiError::new(500, format!("delete failed: {e}")));
        }
        let _ = catalog::save_expected(
            &cfg.models_dir(),
            rel.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            None,
        );
    }
    let _ = catalog::save_expected(&cfg.models_dir(), &name, None);
    Ok(json!({"ok": true, "deleted": name}))
}
