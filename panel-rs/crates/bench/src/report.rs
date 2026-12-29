//! Decision-matrix rendering from collected jsonl rows.

use anyhow::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn load_rows(paths: &[PathBuf]) -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    for p in paths {
        let text = std::fs::read_to_string(p)?;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                rows.push(v);
            }
        }
    }
    Ok(rows)
}

/// Decode tok/s: server `timings.predicted_per_second`, else self-measured.
pub fn row_decode_tok_s(r: &Value) -> Option<f64> {
    let num = |v: Option<&Value>| v.and_then(|x| x.as_f64());
    num(r.pointer("/timings/predicted_per_second"))
        .or_else(|| num(r.pointer("/self_timing/predicted_tok_s")))
}

/// Prompt (prefill) tok/s: server timings, else self-measured.
pub fn row_prompt_tok_s(r: &Value) -> Option<f64> {
    let num = |v: Option<&Value>| v.and_then(|x| x.as_f64());
    num(r.pointer("/timings/prompt_per_second"))
        .or_else(|| num(r.pointer("/self_timing/prompt_tok_s")))
}

fn median(mut xs: Vec<f64>) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = xs.len();
    Some(if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    })
}

fn s<'a>(v: &'a Value, ptr: &str) -> &'a str {
    v.pointer(ptr).and_then(|x| x.as_str()).unwrap_or("")
}

struct Group {
    tag: String,
    gpu: String,
    quant: String,
    offload: String,
    ctx: String,
    cost_hr: Option<f64>,
    decode: Vec<f64>,
    prefill: Vec<f64>,
    cost_per_m_out: Vec<f64>,
    n: usize,
}

pub fn render(rows: &[Value], include_quality: bool) -> String {
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    for r in rows {
        if !include_quality && s(r, "/suite") == "quality" {
            continue;
        }
        let tag = {
            let t = s(r, "/tag");
            if t.is_empty() { "untagged".to_string() } else { t.to_string() }
        };
        let g = groups.entry(tag.clone()).or_insert_with(|| Group {
            tag,
            gpu: gpu_label(r),
            quant: s(r, "/meta/quant").to_string(),
            offload: s(r, "/meta/offload").to_string(),
            ctx: ctx_label(r),
            cost_hr: r.get("cost_hr").and_then(|x| x.as_f64()),
            decode: Vec::new(),
            prefill: Vec::new(),
            cost_per_m_out: Vec::new(),
            n: 0,
        });
        g.n += 1;
        if let Some(t) = row_decode_tok_s(r) {
            g.decode.push(t);
        }
        if let Some(p) = row_prompt_tok_s(r) {
            g.prefill.push(p);
        }
        if let Some(c) = r.get("cost_per_m_out_usd").and_then(|x| x.as_f64()) {
            g.cost_per_m_out.push(c);
        }
    }

    let mut list: Vec<&Group> = groups.values().collect();
    list.sort_by(|a, b| {
        let da = median(a.decode.clone()).unwrap_or(0.0);
        let db = median(b.decode.clone()).unwrap_or(0.0);
        db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut md = String::new();
    md.push_str("# llmnpu-bench decision matrix\n\n");
    md.push_str("| tag | gpu | quant | offload | ctx | prefill t/s | decode t/s | $/hr | $/1M out tok | n |\n");
    md.push_str("|---|---|---|---|---|---:|---:|---:|---:|---:|\n");
    for g in list {
        let dec = median(g.decode.clone()).map(fmt1).unwrap_or_else(|| "-".into());
        let pre = median(g.prefill.clone()).map(fmt1).unwrap_or_else(|| "-".into());
        let cpm = median(g.cost_per_m_out.clone())
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "-".into());
        let chr = g.cost_hr.map(|v| format!("{v:.2}")).unwrap_or_else(|| "-".into());
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            esc(&g.tag),
            esc(if g.gpu.is_empty() { "-" } else { &g.gpu }),
            esc(if g.quant.is_empty() { "-" } else { &g.quant }),
            esc(if g.offload.is_empty() { "-" } else { &g.offload }),
            esc(if g.ctx.is_empty() { "-" } else { &g.ctx }),
            pre,
            dec,
            chr,
            cpm,
            g.n
        ));
    }
    md
}

fn fmt1(v: f64) -> String {
    format!("{v:.1}")
}

fn esc(s: &str) -> String {
    s.replace('|', "\\|")
}

fn gpu_label(r: &Value) -> String {
    let gpu = r.pointer("/meta/gpu");
    match gpu {
        Some(v) => {
            if let Some(name) = v.get("name").and_then(|x| x.as_str()) {
                let vram = v
                    .get("vram_mb")
                    .and_then(|x| x.as_u64())
                    .map(|mb| format!(" {}GB", mb / 1024))
                    .unwrap_or_default();
                let count = v.get("count").and_then(|x| x.as_u64());
                match count {
                    Some(c) => format!("{c}x {name}{vram}"),
                    None => format!("{name}{vram}"),
                }
            } else {
                String::new()
            }
        }
        None => String::new(),
    }
}

fn ctx_label(r: &Value) -> String {
    let from_meta = r.pointer("/meta/ctx").and_then(|x| x.as_u64());
    let from_props = r.pointer("/meta/server/n_ctx").and_then(|x| x.as_u64());
    match from_meta.or(from_props) {
        Some(c) if c >= 1024 => format!("{}K", c / 1024),
        Some(c) => c.to_string(),
        None => String::new(),
    }
}
