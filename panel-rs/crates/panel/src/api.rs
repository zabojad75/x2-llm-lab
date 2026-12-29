//! Panel-owned routes (the `/api/*` subset ported so far) + `/panel`, `/healthz`.
//!
//! M2/M3 slice: status skeleton (live where cheap: webui/decide probes, LLM
//! job ledger), jobs history over the archives, log tails, quantize targets,
//! job-cancel guard. Lifecycle / spawn / GGUF estimation land in M4.

use crate::AppState;
use crate::config::Config;
use crate::guard::{ApiError, require_write};
use crate::util::{self, now_ts, read_tail};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{Local, TimeZone};
use serde::Deserialize;
use serde_json::{Map, Value, json};

pub const QUANTS: [&str; 10] = [
    "Q4_0", "Q4_1", "Q5_0", "Q5_1", "Q8_0", "Q3_K_M", "Q4_K_M", "Q5_K_M", "Q6_K", "IQ4_XS",
];

// ---------------------------------------------------------------- static page

pub async fn panel_page(State(st): State<AppState>) -> Response {
    let path = st.cfg.panel_dir().join("index.html");
    match std::fs::read_to_string(&path) {
        Ok(html) => (
            StatusCode::OK,
            [("content-type", "text/html; charset=utf-8")],
            html,
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [("content-type", "text/plain; charset=utf-8")],
            format!("cannot read {}: {e}", path.display()),
        )
            .into_response(),
    }
}

pub async fn healthz() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "llmnpu-panel-rs",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

// ---------------------------------------------------------------- /api/status

pub async fn status(State(st): State<AppState>) -> Json<Value> {
    let cfg = &st.cfg;
    let gateway = util::gateway_ip();
    let decide_up =
        util::probe_tcp(&gateway, cfg.decide_port, std::time::Duration::from_secs(1)).await;
    let jobs_llm = util::llm_counts(cfg);
    let mut jobs = st.jobs.list();
    jobs.extend(util::llm_jobs(cfg, 8));
    let (cache, last_gpu, last_cpu, sync_gpu, sync_cpu) = {
        let rs = st.runtime.state.lock().unwrap();
        (
            rs.cache.clone(),
            rs.last_gpu.clone(),
            rs.last_cpu.clone(),
            rs.sync_gpu.clone(),
            rs.sync_cpu.clone(),
        )
    };
    let webui = if cache.now.is_empty() {
        util::probe_http(
            &st.http,
            &format!("http://127.0.0.1:{}/health", cfg.webui_port),
            std::time::Duration::from_secs(3),
        )
        .await
    } else {
        cache.webui
    };
    let now = if cache.now.is_empty() {
        Local::now().format("%H:%M:%S").to_string()
    } else {
        cache.now
    };
    let lane = |c: &crate::runtime::LaneCache, last: &crate::runtime::LastLane| {
        json!({
            "up": c.up, "model": c.model, "model_file": last.model,
            "state": c.state, "since": c.since, "detail": c.detail,
            "toks": c.toks, "ctx": last.ctx, "log_tail": c.log_tail,
        })
    };
    let models = if cache.models.is_empty() {
        serde_json::to_value(crate::catalog::download_state(&cfg.models_dir()))
            .unwrap_or_else(|_| json!([]))
    } else {
        serde_json::to_value(&cache.models).unwrap_or_else(|_| json!([]))
    };
    Json(json!({
        "gpu": lane(&cache.gpu, &last_gpu),
        "cpu": lane(&cache.cpu, &last_cpu),
        "npu": {
            "up": cache.npu.up, "loaded": cache.npu.loaded.unwrap_or(false),
            "state": cache.npu.state, "since": cache.npu.since,
            "detail": cache.npu.detail, "log_tail": cache.npu.log_tail,
        },
        "stt": {
            "engine": cache.stt.engine.unwrap_or_default(),
            "up": cache.stt.up, "state": cache.stt.state,
            "since": cache.stt.since, "detail": cache.stt.detail,
            "log_tail": cache.stt.log_tail,
        },
        "webui": webui,
        "ram_free": cache.ram_free,
        "gpu_ram": cache.gpu_ram,
        "cpu_ram": cache.cpu_ram,
        "gpu_ws": cache.gpu_ws,
        "gpu_priv": cache.gpu_priv,
        "cpu_ws": cache.cpu_ws,
        "cpu_priv": cache.cpu_priv,
        "sync": {"gpu": sync_gpu, "cpu": sync_cpu},
        "gateway": gateway,
        "decide_up": decide_up,
        "models": models,
        "jobs": jobs,
        "jobs_llm": jobs_llm,
        "now": now,
    }))
}

// ---------------------------------------------------------------- context estimate

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CtxQueryValue {
    Value(i64),
    /// Syntactically valid integer outside the i64 range. It is still a valid
    /// FastAPI integer, and `_safe_ctx` subsequently reports the range error.
    OutOfRange,
}

fn digit_sequence(value: &str, zero_only: bool) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    if zero_only {
        return value
            .bytes()
            .all(|byte| byte == b'0')
            .then(|| value.to_owned());
    }
    let mut output = String::new();
    for part in value.split('_') {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        output.push_str(part);
    }
    Some(output)
}

/// Pydantic's query-int parser accepts surrounding whitespace, signs,
/// underscores between digits, and decimal strings whose fraction is zero
/// (for example `1.0`), but not exponent or nonzero-fraction strings.
fn parse_ctx_query(value: &str) -> Option<CtxQueryValue> {
    let value = value.trim();
    let (sign, unsigned) = match value.as_bytes().first() {
        Some(b'+') => ("", &value[1..]),
        Some(b'-') => ("-", &value[1..]),
        _ => ("", value),
    };
    let mut pieces = unsigned.split('.');
    let mantissa = pieces.next()?;
    let fraction = pieces.next();
    if pieces.next().is_some() {
        return None;
    }
    let digits = digit_sequence(mantissa, false)?;
    if let Some(fraction) = fraction {
        digit_sequence(fraction, true)?;
    }
    let normalized = format!("{sign}{digits}");
    Some(match normalized.parse::<i64>() {
        Ok(value) => CtxQueryValue::Value(value),
        Err(_) => CtxQueryValue::OutOfRange,
    })
}

fn query_validation_error(detail: Vec<Value>) -> Response {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({ "detail": detail })),
    )
        .into_response()
}

fn missing_query_field(field: &str) -> Value {
    json!({
        "type": "missing",
        "loc": ["query", field],
        "msg": "Field required",
        "input": null,
    })
}

fn invalid_ctx_field(value: &str) -> Value {
    json!({
        "type": "int_parsing",
        "loc": ["query", "ctx"],
        "msg": "Input should be a valid integer, unable to parse string as an integer",
        "input": value,
    })
}

/// GET /api/ctx/estimate?model=<file>&ctx=<n>.
pub async fn ctx_estimate(
    State(st): State<AppState>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let model = query.get("model");
    let ctx = query.get("ctx");
    let mut errors = Vec::new();
    if model.is_none() {
        errors.push(missing_query_field("model"));
    }
    let parsed_ctx = match ctx {
        None => {
            errors.push(missing_query_field("ctx"));
            None
        }
        Some(value) => match parse_ctx_query(value) {
            Some(parsed) => Some(parsed),
            None => {
                errors.push(invalid_ctx_field(value));
                None
            }
        },
    };
    if !errors.is_empty() {
        return query_validation_error(errors);
    }

    let model = model.expect("model presence checked above");
    let path = match crate::catalog::model_path(&st.cfg.models_dir(), model) {
        Ok(path) => path,
        Err(error) => return error.into_response(),
    };
    let ctx = match parsed_ctx.expect("ctx presence checked above") {
        CtxQueryValue::Value(ctx) => match crate::catalog::safe_ctx(ctx) {
            Ok(ctx) => ctx,
            Err(error) => return error.into_response(),
        },
        CtxQueryValue::OutOfRange => {
            return ApiError::new(
                400,
                format!(
                    "ctx must be between {} and {}",
                    crate::catalog::CTX_MIN,
                    crate::catalog::CTX_MAX
                ),
            )
            .into_response();
        }
    };
    let model_file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| model.clone());
    Json(crate::estimate::estimate(
        &st.cfg.models_dir(),
        &model_file,
        ctx,
    ))
    .into_response()
}

// ---------------------------------------------------------------- job history

#[derive(Debug, Deserialize, Default)]
pub struct HistoryQuery {
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// panel.py `_epoch_bound`: epoch seconds, YYYY-MM-DD or YYYY-MM-DDTHH:MM (local).
fn epoch_bound(value: &str, default: f64) -> Result<f64, ApiError> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(default);
    }
    if let Ok(f) = v.parse::<f64>() {
        return Ok(f);
    }
    for fmt in ["%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M", "%Y-%m-%d"] {
        if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(v, fmt)
            && let Some(dt) = Local.from_local_datetime(&naive).single()
        {
            return Ok(dt.timestamp() as f64);
        }
        if let Ok(date) = chrono::NaiveDate::parse_from_str(v, fmt) {
            let naive = date.and_hms_opt(0, 0, 0).unwrap();
            if let Some(dt) = Local.from_local_datetime(&naive).single() {
                return Ok(dt.timestamp() as f64);
            }
        }
    }
    Err(ApiError::new(
        400,
        format!("bad time '{value}' (use epoch or YYYY-MM-DD)"),
    ))
}

pub async fn jobs_history(
    State(st): State<AppState>,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<Value>, ApiError> {
    let cfg = &st.cfg;
    let lo = epoch_bound(&q.start, 0.0)?;
    let hi = epoch_bound(&q.end, now_ts() + 86400.0)?;
    let limit = q.limit.unwrap_or(200).clamp(1, 2000) as usize;

    let mut rows: Vec<Value> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(cfg.run_dir()) {
        let mut paths: Vec<std::path::PathBuf> = rd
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
        for path in paths {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            for line in text.lines() {
                let Ok(rec) = serde_json::from_str::<Value>(line) else {
                    continue;
                };
                let ts = rec.get("ts").and_then(|x| x.as_f64()).unwrap_or(0.0);
                if ts < lo || ts > hi {
                    continue;
                }
                if !q.model.is_empty() {
                    let model = rec.get("model").and_then(|x| x.as_str()).unwrap_or("");
                    if !model.contains(&q.model) {
                        continue;
                    }
                }
                rows.push(rec);
            }
        }
    }
    rows.sort_by(|a, b| {
        let ts = |v: &Value| v.get("ts").and_then(|x| x.as_f64()).unwrap_or(0.0);
        ts(b)
            .partial_cmp(&ts(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // by_model aggregation (panel.py jobs_history)
    let mut by_model: std::collections::BTreeMap<String, Map<String, Value>> = Default::default();
    for rec in &rows {
        let key = rec
            .get("model")
            .and_then(|x| x.as_str())
            .unwrap_or("?")
            .to_string();
        let agg = by_model.entry(key).or_insert_with(|| {
            let mut m = Map::new();
            m.insert("jobs".into(), json!(0));
            m.insert("done".into(), json!(0));
            m.insert("error".into(), json!(0));
            m.insert("refused".into(), json!(0));
            m.insert("aborted".into(), json!(0));
            m.insert("busy_s".into(), json!(0.0));
            m.insert("tokens_out".into(), json!(0));
            m
        });
        let inc = |agg: &mut Map<String, Value>, k: &str| {
            let n = agg.get(k).and_then(|x| x.as_i64()).unwrap_or(0) + 1;
            agg.insert(k.into(), json!(n));
        };
        inc(agg, "jobs");
        let status = rec
            .get("status")
            .and_then(|x| x.as_str())
            .unwrap_or("error");
        if agg.contains_key(status) {
            inc(agg, status);
        }
        let busy = rec.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let cur = agg.get("busy_s").and_then(|x| x.as_f64()).unwrap_or(0.0);
        agg.insert("busy_s".into(), json!(cur + busy));
        let tok = rec
            .pointer("/usage/completion_tokens")
            .and_then(|x| x.as_i64())
            .unwrap_or(0);
        let cur = agg.get("tokens_out").and_then(|x| x.as_i64()).unwrap_or(0);
        agg.insert("tokens_out".into(), json!(cur + tok));
    }
    for agg in by_model.values_mut() {
        let busy = agg.get("busy_s").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let busy_r = util::round_dec(busy, 1);
        agg.insert("busy_s".into(), json!(busy_r));
        let tok = agg
            .get("tokens_out")
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0);
        // panel.py divides by the *rounded* busy_s (CPython round: decimal,
        // ties-to-even) — mirror that exactly.
        let tps = if busy_r > 0.0 {
            json!(util::round_dec(tok / busy_r, 2))
        } else {
            Value::Null
        };
        agg.insert("tok_per_s".into(), tps);
    }

    let count = rows.len();
    let jobs: Vec<Value> = rows.into_iter().take(limit).collect();
    Ok(Json(json!({
        "count": count,
        "by_model": by_model,
        "jobs": jobs,
    })))
}

// ---------------------------------------------------------------- jobs + logs

pub async fn jobs(State(st): State<AppState>) -> Json<Value> {
    Json(json!(st.jobs.list()))
}

pub async fn job_cancel(
    State(st): State<AppState>,
    Path(jid): Path<String>,
    req: axum::extract::Request,
) -> Response {
    let method = req.method().clone();
    // FastAPI fallthrough parity: only POST is a panel route; other methods
    // hit the catch-all and are proxied to Open WebUI.
    if method != Method::POST {
        return crate::proxy::webui_proxy(State(st), req).await;
    }
    if let Err(e) = require_write(&method, req.headers()) {
        return e.into_response();
    }
    if st.jobs.cancel(&jid, &st.cfg).await.is_none() {
        return ApiError::new(404, "no such job").into_response();
    }
    Json(json!({"ok": true})).into_response()
}

#[derive(Debug, Deserialize, Default)]
pub struct LogQuery {
    #[serde(default)]
    pub n: Option<i64>,
}

pub async fn logs(
    State(st): State<AppState>,
    Path(which): Path<String>,
    Query(q): Query<LogQuery>,
) -> Result<Json<Value>, ApiError> {
    let cfg = &st.cfg;
    let path = match which.as_str() {
        "gpu" => cfg.gpu_log(),
        "npu" => cfg.npu_log(),
        "stt" => {
            if crate::process::stt_engine(cfg, &util::gateway_ip()).await == Some("npu") {
                cfg.npu_stt_log()
            } else {
                cfg.stt_log()
            }
        }
        _ => return Err(ApiError::new(404, "unknown log")),
    };
    let n = q.n.unwrap_or(50).clamp(1, 2000) as usize;
    let lines = read_tail(&path, 1_000_000);
    let take = lines.len().saturating_sub(n);
    let tail: Vec<String> = lines.into_iter().skip(take).collect();
    Ok(Json(json!({ "log": tail })))
}

pub async fn quantize_targets() -> Json<Value> {
    Json(json!(QUANTS))
}

/// Helper for tests / future handlers: config accessor kept public.
#[allow(dead_code)]
pub fn _cfg_type_check(_: &Config) {}

// ---------------------------------------------------------------- write routes

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = &raw[i + 1..i + 3];
                if let Ok(value) = u8::from_str_radix(hex, 16) {
                    out.push(value);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_params(req: &axum::extract::Request) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let Some(query) = req.uri().query() else {
        return out;
    };
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        out.insert(percent_decode(key), percent_decode(value));
    }
    out
}

fn validation_response(errors: Vec<Value>) -> Response {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({ "detail": errors })),
    )
        .into_response()
}

fn parse_model_ctx(
    params: &std::collections::HashMap<String, String>,
    model_required: bool,
) -> Result<(String, Option<i64>), Response> {
    let mut errors = Vec::new();
    let model = match params.get("model") {
        Some(value) => Some(value.clone()),
        None => {
            if model_required {
                errors.push(missing_query_field("model"));
            }
            None
        }
    };
    let ctx = match params.get("ctx") {
        None => None,
        Some(value) => match parse_ctx_query(value) {
            Some(CtxQueryValue::Value(ctx)) => Some(ctx),
            Some(CtxQueryValue::OutOfRange) => Some(i64::MAX),
            None => {
                errors.push(invalid_ctx_field(value));
                None
            }
        },
    };
    if !errors.is_empty() {
        return Err(validation_response(errors));
    }
    Ok((model.unwrap_or_default(), ctx))
}

fn require_param(
    params: &std::collections::HashMap<String, String>,
    field: &str,
) -> Result<String, Response> {
    if let Some(value) = params.get(field) {
        return Ok(value.clone());
    }
    Err(validation_response(vec![missing_query_field(field)]))
}

fn to_write_response(result: Result<Value, ApiError>) -> Response {
    match result {
        Ok(value) => Json(value).into_response(),
        Err(error) => error.into_response(),
    }
}

async fn write_preamble(
    st: &AppState,
    req: axum::extract::Request,
) -> Result<std::collections::HashMap<String, String>, Response> {
    if req.method() != Method::POST {
        return Err(crate::proxy::webui_proxy(State(st.clone()), req).await);
    }
    if let Err(error) = require_write(req.method(), req.headers()) {
        return Err(error.into_response());
    }
    Ok(query_params(&req))
}

pub async fn gpu_start(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let (model, ctx) = match parse_model_ctx(&params, true) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let alias = params.get("alias").cloned().unwrap_or_default();
    to_write_response(crate::runtime::gpu_start(&st, &model, ctx, &alias).await)
}

pub async fn gpu_stop(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::gpu_stop(&st).await)
}

pub async fn gpu_restart(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let (model, ctx) = match parse_model_ctx(&params, false) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let alias = params.get("alias").cloned().unwrap_or_default();
    to_write_response(crate::runtime::gpu_restart(&st, &model, ctx, &alias).await)
}

pub async fn cpu_start(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let (model, ctx) = match parse_model_ctx(&params, true) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let alias = params.get("alias").cloned().unwrap_or_default();
    to_write_response(crate::runtime::cpu_start(&st, &model, ctx, &alias).await)
}

pub async fn cpu_stop(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::cpu_stop(&st).await)
}

pub async fn cpu_restart(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let (model, ctx) = match parse_model_ctx(&params, false) {
        Ok(value) => value,
        Err(response) => return response,
    };
    let alias = params.get("alias").cloned().unwrap_or_default();
    to_write_response(crate::runtime::cpu_restart(&st, &model, ctx, &alias).await)
}

pub async fn model_delete(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let model = match require_param(&params, "model") {
        Ok(value) => value,
        Err(response) => return response,
    };
    to_write_response(crate::runtime::model_delete(&st, &model).await)
}

pub async fn decide_start(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::decide_start(&st).await)
}

pub async fn npu_start(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::npu_start(&st).await)
}

pub async fn npu_stop(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::npu_stop(&st).await)
}

pub async fn npu_restart(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::npu_restart(&st).await)
}

pub async fn stt_start(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::stt_start(&st).await)
}

pub async fn stt_stop(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::stt_stop(&st).await)
}

pub async fn stt_restart(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    if let Err(response) = write_preamble(&st, req).await {
        return response;
    }
    to_write_response(crate::runtime::stt_restart(&st).await)
}

fn valid_download_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
    else {
        return false;
    };
    !rest.is_empty()
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '\'')
        && url.to_lowercase().contains(".gguf")
}

async fn hf_size(http: &reqwest::Client, url: &str) -> u64 {
    let request = http
        .request(reqwest::Method::HEAD, url)
        .header("User-Agent", "curl/8");
    let Ok(Ok(response)) =
        tokio::time::timeout(std::time::Duration::from_secs(15), request.send()).await
    else {
        return 0;
    };
    response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0)
}

pub async fn download(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let url_raw = match require_param(&params, "url") {
        Ok(value) => value,
        Err(response) => return response,
    };
    let mut url = url_raw.trim().to_owned();
    if url.contains("huggingface.co") && url.contains("/blob/") {
        url = url.replacen("/blob/", "/resolve/", 1);
    }
    if !valid_download_url(&url) {
        return ApiError::new(400, "must be a direct http(s) URL to a .gguf file").into_response();
    }
    let name_raw = params.get("name").map(|v| v.trim()).unwrap_or("");
    let default_name = url
        .split('?')
        .next()
        .unwrap_or("")
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("");
    let candidate = if name_raw.is_empty() {
        default_name
    } else {
        name_raw
    };
    let fname = match crate::catalog::safe_model_name(candidate) {
        Ok(name) => name,
        Err(error) => return error.into_response(),
    };
    let cfg = &st.cfg;
    let final_path = cfg.models_dir().join(&fname);
    if final_path.exists() {
        return ApiError::new(409, format!("{fname} already exists")).into_response();
    }
    if st.jobs.is_running("download") {
        return ApiError::new(409, "a download is already running").into_response();
    }
    let part = cfg.models_dir().join(format!("{fname}.part"));
    if part.exists() && crate::catalog::gguf_magic(&part).as_ref() != Some(b"GGUF") {
        let _ = std::fs::remove_file(&part);
    }
    let size = hf_size(&st.http, &url).await;
    if size > 0 {
        let _ = crate::catalog::save_expected(&cfg.models_dir(), &fname, Some(size));
    }
    let args = vec![
        "-L".to_owned(),
        "--fail".to_owned(),
        "-C".to_owned(),
        "-".to_owned(),
        "--retry".to_owned(),
        "60".to_owned(),
        "--retry-all-errors".to_owned(),
        "--retry-delay".to_owned(),
        "3".to_owned(),
        "--connect-timeout".to_owned(),
        "20".to_owned(),
        "-o".to_owned(),
        part.to_string_lossy().into_owned(),
        url,
    ];
    let job = st.jobs.spawn(
        "download",
        format!("⤓ {fname}"),
        "curl".to_owned(),
        args,
        crate::jobs::JobCompletion::Download {
            part,
            final_path,
            expected: (size > 0).then_some(size),
        },
    );
    Json(json!({"ok": true, "job": job, "file": fname, "size": size})).into_response()
}

pub async fn quantize(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let mut errors = Vec::new();
    if !params.contains_key("model") {
        errors.push(missing_query_field("model"));
    }
    if !params.contains_key("quant") {
        errors.push(missing_query_field("quant"));
    }
    if !errors.is_empty() {
        return validation_response(errors);
    }
    let model = params.get("model").cloned().unwrap_or_default();
    let quant = params.get("quant").cloned().unwrap_or_default();
    let cfg = &st.cfg;
    let src = match crate::catalog::model_path(&cfg.models_dir(), &model) {
        Ok(path) => path,
        Err(error) => return error.into_response(),
    };
    if !QUANTS.contains(&quant.as_str()) {
        return ApiError::new(400, format!("unknown quant {quant}")).into_response();
    }
    if st.jobs.is_running("quantize") {
        return ApiError::new(409, "a quantize job is already running").into_response();
    }
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let out_name = format!("{stem}-{quant}.gguf");
    let out = cfg.models_dir().join(&out_name);
    let job = st.jobs.spawn(
        "quantize",
        format!("⚙ {out_name}"),
        cfg.quantizer_path().to_string_lossy().into_owned(),
        vec![cfg.to_win(&src), cfg.to_win(&out), quant],
        crate::jobs::JobCompletion::None,
    );
    Json(json!({"ok": true, "job": job, "out": out_name})).into_response()
}

fn valid_npu_repo(repo: &str) -> bool {
    let parts: Vec<&str> = repo.split('/').collect();
    if parts.len() != 2 {
        return false;
    }
    let valid_part = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    if !valid_part(parts[0]) {
        return false;
    }
    match parts[1].split_once(':') {
        Some((name, precision)) => valid_part(name) && valid_part(precision),
        None => valid_part(parts[1]),
    }
}

pub async fn npu_pull(State(st): State<AppState>, req: axum::extract::Request) -> Response {
    let params = match write_preamble(&st, req).await {
        Ok(params) => params,
        Err(response) => return response,
    };
    let repo_raw = match require_param(&params, "repo") {
        Ok(value) => value,
        Err(response) => return response,
    };
    let repo = repo_raw.trim().to_owned();
    if !valid_npu_repo(&repo) {
        return ApiError::new(400, "bad model id, expected org/name[:precision]").into_response();
    }
    if st.jobs.is_running("npull") {
        return ApiError::new(409, "an NPU pull is already running").into_response();
    }
    let cfg = &st.cfg;
    let args = vec![
        "/c".to_owned(),
        cfg.to_win(&cfg.geniex_path()),
        "--data-dir".to_owned(),
        cfg.to_win(&cfg.win_root.join("geniex").join("models").join("geniex")),
        "--skip-update".to_owned(),
        "pull".to_owned(),
        repo.clone(),
    ];
    let job = st.jobs.spawn(
        "npull",
        format!("NPU ⤓ {repo}"),
        cfg.cmd_exe().to_owned(),
        args,
        crate::jobs::JobCompletion::None,
    );
    Json(json!({"ok": true, "job": job})).into_response()
}
