//! llmnpu-bench — OpenAI-compatible benchmark client + decision-matrix reporter.
//!
//! First Rust file of the Python→Rust rewrite (plan M1). Used directly on the
//! vast.ai instance for Phase A (quant matrix, GPU ladder, API cost model).
//!
//! Subcommands:
//!   run        run a prompt suite against an OpenAI-compatible endpoint,
//!              emit jsonl rows with the same `timings`/`usage` field names
//!              the panel's gateway writes into run/jobs-*.jsonl
//!   agreement  greedy-output agreement between two runs (quant quality gate)
//!   report     render the quant x GPU x ctx decision matrix (markdown)

mod client;
mod meta;
mod prompts;
mod report;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Parser)]
#[command(
    name = "llmnpu-bench",
    version,
    about = "Benchmark OpenAI-compatible LLM servers and render the GPU/quant decision matrix"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run a prompt suite against an endpoint and emit jsonl rows
    Run(RunArgs),
    /// Score greedy outputs against a reference run (quant quality battery)
    Agreement(AgreementArgs),
    /// Render the decision matrix (markdown) from collected jsonl rows
    Report(ReportArgs),
}

#[derive(Args)]
struct RunArgs {
    /// Base URL of the OpenAI-compatible server (llama-server, vLLM, ...)
    #[arg(long, default_value = "http://127.0.0.1:8081")]
    url: String,
    /// Served model name (default: first id from GET /v1/models)
    #[arg(long)]
    model: Option<String>,
    /// Prompt suite: short | long | standard | quality
    #[arg(long, default_value = "standard")]
    suite: String,
    /// Max tokens to generate per prompt
    #[arg(long, default_value_t = 400)]
    max_tokens: u32,
    /// Output jsonl file (rows are appended)
    #[arg(long)]
    out: PathBuf,
    /// Instance cost in USD/hour — enables $/1M output-token computation
    #[arg(long)]
    cost_hr: Option<f64>,
    /// Config label for the report, e.g. iq2_xxs_4090_ngl22 (default: derived)
    #[arg(long)]
    tag: Option<String>,
    /// Extra meta key=value, repeatable (quant=..., offload=..., ctx=...)
    #[arg(long = "meta")]
    meta: Vec<String>,
    /// Request timeout per prompt in seconds
    #[arg(long, default_value_t = 900)]
    timeout: u64,
}

#[derive(Args)]
struct AgreementArgs {
    /// Reference run jsonl (must contain outputs, e.g. Q8_K_XL quality suite)
    #[arg(long)]
    reference: PathBuf,
    /// Candidate run jsonl
    #[arg(long)]
    candidate: PathBuf,
    /// Optional output file for the agreement json
    #[arg(long)]
    out: Option<PathBuf>,
}

#[derive(Args)]
struct ReportArgs {
    /// One or more jsonl files produced by `run`
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// Markdown output path (default: stdout)
    #[arg(long)]
    out: Option<PathBuf>,
    /// Also include suite=quality rows in the speed table
    #[arg(long)]
    include_quality: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Run(a) => cmd_run(a).await,
        Cmd::Agreement(a) => cmd_agreement(a),
        Cmd::Report(a) => cmd_report(a),
    }
}

fn now_ts() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

async fn cmd_run(a: RunArgs) -> Result<()> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(a.timeout))
        .build()?;
    let base = a.url.trim_end_matches('/').to_string();

    let model = match &a.model {
        Some(m) => m.clone(),
        None => client::first_model(&http, &base).await?,
    };
    let sys = meta::detect().await;
    let server = meta::fetch_props(&http, &base).await;

    let mut extra: Map<String, Value> = Map::new();
    for kv in &a.meta {
        if let Some((k, v)) = kv.split_once('=') {
            // treat integer/float-looking values as numbers, everything else as string
            let val = if let Ok(i) = v.parse::<i64>() {
                json!(i)
            } else if let Ok(f) = v.parse::<f64>() {
                json!(f)
            } else {
                json!(v)
            };
            extra.insert(k.trim().to_string(), val);
        }
    }

    let prompts = prompts::suite(&a.suite)?;
    if prompts.is_empty() {
        anyhow::bail!("unknown suite '{}'", a.suite);
    }
    let greedy = a.suite == "quality";
    let max_tokens = if greedy { 160 } else { a.max_tokens };

    if let Some(parent) = a.out.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let mut summary = Vec::new();
    for p in &prompts {
        let t0 = std::time::Instant::now();
        let out = client::chat_sse(
            &http,
            &base,
            &model,
            &p.text,
            max_tokens,
            if greedy { Some(0.0) } else { None },
        )
        .await
        .with_context(|| format!("prompt {}", p.id))?;
        let duration = t0.elapsed().as_secs_f64();

        let mut row = Map::new();
        row.insert("ts".into(), json!(now_ts()));
        row.insert(
            "tag".into(),
            json!(a
                .tag
                .clone()
                .unwrap_or_else(|| format!("{}-{}", model, a.suite))),
        );
        row.insert("suite".into(), json!(a.suite));
        row.insert("prompt_id".into(), json!(p.id));
        row.insert("model".into(), json!(model));
        row.insert("endpoint".into(), json!(base));
        row.insert("duration".into(), json!(duration));
        row.insert("max_tokens".into(), json!(max_tokens));
        if let Some(t) = &out.timings {
            row.insert("timings".into(), t.clone());
        }
        if let Some(u) = &out.usage {
            row.insert("usage".into(), u.clone());
        }
        row.insert(
            "self_timing".into(),
            json!({
                "ttft_ms": out.ttft_ms,
                "total_ms": out.total_ms,
                "predicted_n": out.self_predicted_n,
                "predicted_tok_s": out.self_predicted_tok_s,
                "prompt_n": out.self_prompt_n,
                "prompt_tok_s": out.self_prompt_tok_s,
            }),
        );

        // derived cost fields when the instance price is known
        let tg = report::row_decode_tok_s(&row_value(&row));
        let pp = report::row_prompt_tok_s(&row_value(&row));
        if let Some(cost_hr) = a.cost_hr {
            if let Some(tg) = tg {
                if tg > 0.0 {
                    row.insert(
                        "cost_per_m_out_usd".into(),
                        json!(cost_hr / (tg * 3600.0) * 1e6),
                    );
                }
            }
            row.insert("cost_hr".into(), json!(cost_hr));
            let _ = pp;
        }

        let mut meta = Map::new();
        for (k, v) in &sys {
            meta.insert(k.clone(), v.clone());
        }
        if let Some(s) = &server {
            meta.insert("server".into(), s.clone());
        }
        for (k, v) in &extra {
            meta.insert(k.clone(), v.clone());
        }
        if let Some(tg) = tg {
            meta.insert("tok_s_decode".into(), json!(tg));
        }
        if let Some(pp) = pp {
            meta.insert("tok_s_prefill".into(), json!(pp));
        }
        row.insert("meta".into(), Value::Object(meta));

        if greedy {
            row.insert("output".into(), json!(out.output));
        }

        let line = serde_json::to_string(&Value::Object(row))?;
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&a.out)?;
        writeln!(f, "{line}")?;

        summary.push((
            p.id.clone(),
            tg.unwrap_or(0.0),
            pp.unwrap_or(0.0),
            out.output.chars().take(60).collect::<String>().replace('\n', " "),
        ));
    }

    println!(
        "{:<14} {:>9} {:>9}  {}",
        "prompt", "dec t/s", "pre t/s", "output…"
    );
    for (id, tg, pp, head) in summary {
        println!("{id:<14} {tg:>9.1} {pp:>9.1}  {head}");
    }
    println!("rows appended to {}", a.out.display());
    Ok(())
}

fn row_value(m: &Map<String, Value>) -> Value {
    Value::Object(m.clone())
}

fn cmd_agreement(a: AgreementArgs) -> Result<()> {
    let reference = report::load_rows(&[a.reference.clone()])?;
    let candidate = report::load_rows(&[a.candidate.clone()])?;

    let mut ref_map: BTreeMap<String, String> = BTreeMap::new();
    for r in &reference {
        if let (Some(id), Some(out)) = (output_of(r), text_of(r, "output")) {
            ref_map.insert(id, out);
        }
    }
    let mut cand_map: BTreeMap<String, String> = BTreeMap::new();
    for r in &candidate {
        if let (Some(id), Some(out)) = (output_of(r), text_of(r, "output")) {
            cand_map.insert(id, out);
        }
    }
    if ref_map.is_empty() || cand_map.is_empty() {
        anyhow::bail!("no rows with outputs found (run the quality suite first)");
    }

    let mut results = Vec::new();
    let mut sum_lcs = 0.0f64;
    let mut sum_exact = 0.0f64;
    let mut n = 0usize;
    for (id, ref_out) in &ref_map {
        let Some(cand_out) = cand_map.get(id) else {
            continue;
        };
        let exact = if ref_out.trim() == cand_out.trim() { 1.0 } else { 0.0 };
        let rw = words(ref_out);
        let cw = words(cand_out);
        let lcs = lcs_len(&rw, &cw) as f64 / rw.len().max(1) as f64;
        sum_lcs += lcs;
        sum_exact += exact;
        n += 1;
        results.push(json!({"prompt_id": id, "exact": exact, "word_agreement": lcs}));
    }
    if n == 0 {
        anyhow::bail!("no overlapping prompt ids between reference and candidate");
    }
    let report = json!({
        "n": n,
        "exact_agreement": sum_exact / n as f64,
        "mean_word_agreement": sum_lcs / n as f64,
        "details": results,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    if let Some(out) = a.out {
        std::fs::write(&out, serde_json::to_string_pretty(&report)? + "\n")?;
        eprintln!("written {}", out.display());
    }
    Ok(())
}

fn output_of(v: &Value) -> Option<String> {
    v.get("prompt_id").and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn text_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| w.to_string()).collect()
}

fn lcs_len(a: &[String], b: &[String]) -> usize {
    let (m, n) = (a.len(), b.len());
    let mut prev = vec![0usize; n + 1];
    let mut cur = vec![0usize; n + 1];
    for i in 1..=m {
        for j in 1..=n {
            cur[j] = if a[i - 1] == b[j - 1] {
                prev[j - 1] + 1
            } else {
                prev[j].max(cur[j - 1])
            };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[n]
}

fn cmd_report(a: ReportArgs) -> Result<()> {
    let rows = report::load_rows(&a.inputs)?;
    let md = report::render(&rows, a.include_quality);
    match a.out {
        Some(p) => {
            std::fs::write(&p, &md)?;
            println!("written {}", p.display());
        }
        None => println!("{md}"),
    }
    Ok(())
}
