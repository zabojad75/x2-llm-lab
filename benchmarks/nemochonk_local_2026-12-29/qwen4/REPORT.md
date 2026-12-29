# Qwen4 M4p2 head-to-head — local CPU lane (Qwen4-35B-A3B Q4_K_M + MTP)

Date: 2026-12-29 · Repo under test: `/home/fabien/llmnpu-m4p2-qwen4` (baseline `panel-rs` +
`prompt_m4p2_qwen4.txt`, identical to the NemoChonk XL prompt except 4 environment lines)
Session: `ses_d3e8d7150ffe0njlre9ue1Gj29` — "Qwen4 local M4p2: model catalog + ctx"
Model: Qwen4-35B-A3B (ggml-org Q4_K_M, 3 shards) + MTP sidecar `mtp-Qwen4-35B-A3B-Q4_0.gguf`,
CPU lane :8082 via the Rust panel, ctx 262144, tuning `-t 16 -ctk f16 -ctv f16 -np 1`,
build b13729-e555b548a. Gateway decision `CPU` for all 134 jobs.

## Speed (gateway jobs in session window)

| Metric | IQ2_XXS (Dec 28) | Q2_K_XL (Dec 28) | **Qwen4 (Dec 29)** |
|---|---:|---:|---:|
| Decode median (n) | 14.98 (63) | 13.70 (50) | **29.05 (123)** |
| Decode min / max | 14.16 / 15.91 | 0.94 / 16.91 | 21.59 / 46.46 |
| Prefill median (n) | 30.51 (63) | 27.66 (50) | **78.86 (123)** |
| Prefill min / max | 23.13 / 33.71 | 19.72 / 49.32 | 54.97 / 112.53 |
| Wall time | 2 h 14 min 42 s | 3 h 59 min 08 s (incl. 1 h 30 sleep) | 2 h 33 min 21 s (no sleeps) |
| Active wall | 2 h 14 min 42 s | 2 h 28 min 49 s | ~2 h 33 min |

Qwen4 is **2.1× faster per decoded token and 2.9× faster per prefilled token** than NemoChonk
Q2_K_XL — but it produced **3× the tokens** (197,956 output vs 66,088 / 67,557; 161,469 input vs
112,934; 16.3 M cache-read vs 7.0 M / 9.0 M), with 133 assistant turns vs 69 / 83 and 172 tool
calls vs 115 / 123. Net wall time landed the same as NemoChonk (~2.5 h active). One context
compaction occurred (session touched the context limit once).

## Time split — prefill vs decode vs tools (same method as NemoChonk)

Method: active wall = session span minus machine sleep (Q2_K_XL had 1 h 30 min sleep);
in-request time = union of gateway job intervals; tools/overhead = gaps between them;
decode = opencode output tokens ÷ measured decode rate (llama-server timings);
prefill = in-request − decode (implied prefill rate cross-checks the timed-job rate).

| | IQ2_XXS (NemoChonk) | Q2_K_XL (NemoChonk) | **Qwen4** |
|---|---:|---:|---:|
| Active wall | 2 h 14 min 42 s (8,082 s) | 2 h 28 min 49 s (8,929 s) | 2 h 33 min 21 s (9,201 s) |
| In LLM requests | 8,038 s (99.5 %) | 8,874 s (99.4 %) | 8,790 s (95.5 %) |
| **Prefill (prompt processing)** | **59 min (44 %)** | **66 min (45 %)** | **28 min (18 %)** |
| **Decode (generation)** | **75 min (56 %)** | **82 min (55 %)** | **118 min (77 %)** |
| Tools + opencode overhead (gaps) | 44 s (0.5 %) | 55 s (0.6 %) | 412 s (4.5 %) |
| Uncached prompt tokens | 118,099 | 112,934 | 161,469 |
| Output tokens (opencode) | 67,557 | 66,088 | 197,956 |
| Decode rate (measured) | 15.05 t/s | 13.51 t/s | 27.87 t/s |
| Implied prefill rate | 33.3 t/s | 28.4 t/s | 95.7 t/s |

Qwen4 cut prompt-reading time to ~28 min (2–3× faster prefill) but more than doubled the generation
time (118 vs 75–82 min) by emitting 3× the tokens — decode +37–43 min vs prefill −31–38 min → the
same total. Tool/opencode time is a rounding error in all three runs (Qwen4 ran more tool time,
7 min, because it drove temp Python/Rust parity panels itself).

## Quality — independent validation (no self-reporting)

| Check | Result |
|---|---|
| `cargo test -p llmnpu-gguf` | **13 unit + 1 integration passed** (`+ 2.07 s`, `0.47 s`) |
| `cargo test -p llmnpu-panel` | **15 passed** |
| `clippy -p llmnpu-gguf -p llmnpu-panel --all-targets -- -D warnings` | clean |
| `cargo fmt --check` / `cargo build --release` | clean / built |
| **External oracle eval** (`m4p2_eval.py`: candidate release panel :8191 vs production :8188 — `/api/status.models`, every local model × ctx {512, 16K, 64K, 262K}, 14 error/validation/guard cases) | **114 / 114 passed, 0 mismatches** |
| Candidate's Python-reference parity harness (temp Python :8190 vs candidate :8191, `parity_check.py`) | **107 passed, 0 failed** (reproduced) |
| GGUF CLI parity vs baseline (`llmnpu-gguf` on all 19 local GGUFs) | **19 / 19 byte-identical** |
| Compliance: files changed outside `panel-rs/` | none (only `panel/__pycache__` from its temp Python run) |

Files: `crates/gguf/src/lib.rs` (+243: `Derived { kv_bytes_per_token, moe, mtp_layers }`,
`Gguf::derived()`, `read_derived()`, hybrid trunk / per-layer KV / MTP-tail logic, CLI untouched);
`gguf/src/tests.rs` (+337: 13 tests incl. `derives_match_python_for_real_models` over 7 real
models); `panel/src/catalog.rs` (+369: `download_state` etc.); `panel/src/estimate.rs` (+160);
`panel/src/api.rs` (+270/-14: `/api/status.models` + `ctx_estimate` handler with FastAPI/starlette
query grammar + pydantic int grammar); `panel/src/tests.rs` (+826: 15 tests);
`main.rs` route registration; `Cargo.toml` dep; `parity_check.py` (+66: models catalog + estimate
checks, 13 error queries, 26 ctx-grammar variants, host guard). `config.rs`, `guard.rs`,
`proxy.rs`, `util.rs`: clippy/fmt-only cleanups, no behaviour change.

**Validation fixes needed: 0** (same as XL; IQ2 needed 1 coercion fix).
Comparison of validation breadth: parity harness 107 checks (XL 61, IQ2 48); Rust tests 28
(13 gguf + 15 panel; XL 11+2+5=18, IQ2 8+2+7=17); independent oracle eval 114/114.

## Deviations / gaps found in review

1. **No GGUF parse cache** (documented by the agent): Python caches `_gguf_parse` per path;
   the candidate re-parses the GGUF header on every `/api/ctx/estimate` call →
   **≈ 1.4–2.5 s per call** (Qwen4 shard 1.45 s, Q2_K_XL 2.49 s) vs **≈ 17–18 ms** on the
   production panel / cached Python. Values identical; UI ctx-slider latency would suffer.
   (Production M5 added exactly this cache; a small follow-up would close the gap.)
2. JSON key order alphabetical (serde_json BTreeMap) vs Python insertion order — parsed-equal.
3. Float text `7.83e-5` vs Python `7.83e-05` — same f64.
4. Pathological inputs: negative `nextn_predict_layers` clamps to 0; non-integer
   `.expected.json` values skipped; ASCII-only regex classes; non-int scalar `key_length`
   fallback differs (all documented, none reachable via the catalog).

## Verdict

**Quality: strong — functionally equivalent to the reference (0 fixes, 114/114 oracle parity,
107/107 Python parity, CLI unchanged) with the most thorough tests/parity coverage of the three
runs, clean clippy/fmt, documented deviations, and no out-of-scope edits.** The one real gap is
the missing GGUF parse cache (per-request estimate latency ~100× slower than the cached paths).
Speed: 2–3× faster per token than NemoChonk, but ~3× more tokens → same ~2.5 h wall time.

## Artifacts

- `session_stats.json`, `parity_check.txt`, `m4p2_qwen4.patch`, `m4p2_qwen4_sources.tar.gz`
- `../qwen4_session.log` — full opencode run log including the agent's final summary
- Session: `ses_d3e8d7150ffe0njlre9ue1Gj29`; external eval ran `m4p2_eval.py --oracle 8188 --cand 8191` → 114 passed, 0 failed
