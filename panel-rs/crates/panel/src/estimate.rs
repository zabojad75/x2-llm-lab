//! Static GPU/CPU RAM estimates ported from `panel.py`.

use crate::{
    catalog::{model_total_size, mtp_sidecar},
    util::round_dec,
};
use llmnpu_gguf::{DerivedMetadata, read_derived_metadata};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::UNIX_EPOCH;

struct CachedDerived {
    len: u64,
    mtime_ns: u128,
    derived: DerivedMetadata,
}
static DERIVED_CACHE: LazyLock<Mutex<HashMap<PathBuf, CachedDerived>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn cached_derived(path: &Path) -> Option<DerivedMetadata> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    if let Ok(cache) = DERIVED_CACHE.lock()
        && let Some(cached) = cache.get(path)
        && cached.len == meta.len()
        && cached.mtime_ns == mtime_ns
    {
        return Some(cached.derived.clone());
    }
    let derived = read_derived_metadata(path).ok()?;
    if let Ok(mut cache) = DERIVED_CACHE.lock() {
        cache.insert(
            path.to_path_buf(),
            CachedDerived {
                len: meta.len(),
                mtime_ns,
                derived: derived.clone(),
            },
        );
    }
    Some(derived)
}

pub const GPU_OVERHEAD_GB: f64 = 2.5;
const KV_Q8_FACTOR: f64 = 1.0625 / 2.0;
const CPU_MOE_TOUCHED_FRAC: f64 = 1.0 / 3.0;

const CPU_TUNING: &str = "-t 18 -ctk q8_0 -ctv q8_0 -np 1";
const CPU_MODEL_TUNING: [(&str, &str); 3] = [
    ("qwen4", "-t 16 -ctk f16 -ctv f16 -np 1"),
    ("thinkingcap-qwen4", "-t 16 -ctk f16 -ctv f16 -np 1"),
    ("nemochonk", "-t 10 -tb 18 -ctk q8_0 -ctv q8_0 -np 1"),
];

/// CPU lane tuning string, matched by case-insensitive filename prefix.
pub fn cpu_tuning(model_file: &str) -> &'static str {
    let name = model_file.to_lowercase();
    for (prefix, tuning) in CPU_MODEL_TUNING {
        if name.starts_with(prefix) {
            return tuning;
        }
    }
    CPU_TUNING
}

/// GPU KV element-byte factor relative to fp16.
pub fn kv_bytes_factor(model_file: &str) -> f64 {
    if model_file.to_lowercase().starts_with("qwen_qwen3.6") {
        1.0625 / 2.0
    } else {
        1.0
    }
}

/// CPU lane defaults to q8_0 KV; Qwen4 is the f16 override.
pub fn cpu_kv_bytes_factor(model_file: &str) -> f64 {
    let name = model_file.to_lowercase();
    for (prefix, tuning) in CPU_MODEL_TUNING {
        if name.starts_with(prefix) && tuning.contains("f16") {
            return 1.0;
        }
    }
    KV_Q8_FACTOR
}

struct RamParts {
    weights_gb: f64,
    kv_gb_per_tok_fp16: f64,
    derived: DerivedMetadata,
}

fn ram_parts(models_dir: &Path, model_file: &str) -> Option<RamParts> {
    let weights = model_total_size(models_dir, model_file).ok()?;
    if weights == 0 {
        return None;
    }
    let derived = cached_derived(&models_dir.join(model_file))?;
    let kv_bytes = derived.kv_bytes_per_token_fp16?;
    Some(RamParts {
        weights_gb: weights as f64 / 1e9,
        kv_gb_per_tok_fp16: kv_bytes as f64 / 1e9,
        derived,
    })
}

fn sidecar_gb(models_dir: &Path, model_file: &str) -> f64 {
    let Some(path) = mtp_sidecar(models_dir, model_file) else {
        return 0.0;
    };
    path.metadata()
        .map(|metadata| metadata.len() as f64 / 1e9)
        .unwrap_or(0.0)
}

/// The all-null fallback returned when GGUF metrics are unavailable.
pub fn empty_estimate(model_file: &str, ctx: i64) -> Value {
    json!({
        "model": model_file,
        "ctx": ctx,
        "need_gb": null,
        "weights_gb": null,
        "overhead_gb": null,
        "kv_gb_per_tok": null,
        "kv_gb_per_tok_fp16": null,
        "kv_cpu_gb_per_tok": null,
        "weights_pinned_gb": null,
        "moe": null,
        "sidecar_gb": null,
        "need_cpu_gb": null,
        "kv_cpu_label": null,
    })
}

/// Static GPU need for one model/context (`panel.py _gpu_ram_need`).
pub fn gpu_ram_need(models_dir: &Path, model_file: &str, ctx: i64) -> Option<f64> {
    let parts = ram_parts(models_dir, model_file)?;
    Some(
        parts.weights_gb
            + GPU_OVERHEAD_GB
            + sidecar_gb(models_dir, model_file)
            + parts.kv_gb_per_tok_fp16 * kv_bytes_factor(model_file) * ctx as f64,
    )
}

/// Static CPU need for one model/context (`panel.py _cpu_ram_need`).
pub fn cpu_ram_need(models_dir: &Path, model_file: &str, ctx: i64) -> Option<f64> {
    let parts = ram_parts(models_dir, model_file)?;
    let pinned = if parts.derived.is_moe {
        parts.weights_gb * CPU_MOE_TOUCHED_FRAC
    } else {
        parts.weights_gb
    };
    Some(
        pinned
            + GPU_OVERHEAD_GB
            + sidecar_gb(models_dir, model_file)
            + parts.kv_gb_per_tok_fp16 * cpu_kv_bytes_factor(model_file) * ctx as f64,
    )
}

/// Estimate both lanes for one validated model and context.
pub fn estimate(models_dir: &Path, model_file: &str, ctx: i64) -> Value {
    let Some(parts) = ram_parts(models_dir, model_file) else {
        return empty_estimate(model_file, ctx);
    };
    let sidecar = sidecar_gb(models_dir, model_file);
    let gpu_kv = parts.kv_gb_per_tok_fp16 * kv_bytes_factor(model_file);
    let cpu_kv = parts.kv_gb_per_tok_fp16 * cpu_kv_bytes_factor(model_file);
    let pinned_weights = if parts.derived.is_moe {
        parts.weights_gb * CPU_MOE_TOUCHED_FRAC
    } else {
        parts.weights_gb
    };
    let need = parts.weights_gb
        + GPU_OVERHEAD_GB
        + sidecar
        + parts.kv_gb_per_tok_fp16 * kv_bytes_factor(model_file) * ctx as f64;
    let need_cpu = pinned_weights
        + GPU_OVERHEAD_GB
        + sidecar
        + parts.kv_gb_per_tok_fp16 * cpu_kv_bytes_factor(model_file) * ctx as f64;
    let kv_cpu_label = if cpu_tuning(model_file).contains("f16") {
        "f16"
    } else {
        "q8_0"
    };

    json!({
        "model": model_file,
        "ctx": ctx,
        "need_gb": round_dec(need, 1),
        "weights_gb": parts.weights_gb,
        "overhead_gb": GPU_OVERHEAD_GB,
        "kv_gb_per_tok": gpu_kv,
        "kv_gb_per_tok_fp16": parts.kv_gb_per_tok_fp16,
        "kv_cpu_gb_per_tok": cpu_kv,
        "weights_pinned_gb": pinned_weights,
        "moe": parts.derived.is_moe,
        "sidecar_gb": round_dec(sidecar, 2),
        "need_cpu_gb": round_dec(need_cpu, 2),
        "kv_cpu_label": kv_cpu_label,
    })
}
