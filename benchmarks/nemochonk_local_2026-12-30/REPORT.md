# ThinkingCap-Qwen4-35B-A3B M4p2 head-to-head — local CPU lane

Date: 2026-12-30 · Repo under test: `/home/fabien/llmnpu-m4p2-thinkingcap` (pristine baseline copy of
`llmnpu-m4p2-glimmer` + `prompt_m4p2_thinkingcap.txt`, identical to the Qwen4 XL prompt except the repo
path and the loaded-model line)
Session: `ses_d39966960ffemECi5IaNH2NK99` — "ThinkingCap local M4p2: model catalog + ctx"
Model: `ThinkingCap-Qwen4-35B-A3B` (BottleCap AI fine-tune of Qwen4-35B-A3B, Q4_K_M, 2 shards,
35.18 GB) + extracted MTP sidecar `mtp-ThinkingCap-Qwen4-35B-A3B-Q5_K.gguf` (from shard 1 `blk.40`,
Q5_K, 1.49 GB), CPU lane :8082 via the Rust panel, ctx 262144, tuning `-t 16 -ctk f16 -ctv f16 -np 1`,
build b13729-e555b548a. Gateway decision `CPU` for all 107 jobs.

## Setup notes

- **Download**: `bottlecapai/ThinkingCap-Qwen4-35B-A3B-GGUF` `Q4_K_M` (2 shards, SHA-256 verified).
- **MTP sidecar**: extracted from shard 1 (`blk.40.*` + `output.weight` + `token_embd.weight`, 32
  tensors, metadata copied from the proven stock Qwen4 sidecar). First attempt copied from the unaligned
  header end (GGUF pads the data section to 32 → tensor reads shifted by 5 bytes → 0% acceptance, decode
  12 t/s); after the alignment fix the tensor bytes are identical to shard 1 and **MTP acceptance is
  72.6%** (mean len 2.80; smoke short: dec 34.9 / pre 78.7 t/s).
- **Panel**: added `thinkingcap-qwen4` → same tuning as Qwen4 (`-t 16 -ctk f16 -ctv f16 -np 1`) and
  `default_ctx` 131072; Rust panel tests/clippy/fmt clean, release rebuilt, restarted.
- **opencode**: added `unsloth/ThinkingCap-Qwen4-35B-A3B` model entry (`opencode.jsonc.bak-20261230`).
- Model default reasoning effort (no override), same as the stock Qwen4 run.

## Speed (gateway jobs in session window)

| Metric | Qwen4 Q4_K_M (Dec 29) | **ThinkingCap Q4_K_M** | Delta |
|---|---:|---:|---:|
| Decode median (n) | 29.05 (123) | **26.24 (92)** | −9.7 % |
| Decode min / max | 21.59 / 46.46 | 20.93 / 42.80 | — |
| Prefill median (n) | 78.86 (123) | **78.84 (92)** | ~0 |
| Prefill min / max | 54.97 / 112.53 | 57.53 / 119.78 | — |
| **Wall time** | **2 h 33 min 21 s** (9,201 s) | **1 h 29 min 34 s** (5,374 s) | **−41.6 %** |
| Output tokens | 197,956 | **104,048** | **−47.4 %** |
| Input tokens | 161,469 | 124,183 | −23.1 % |
| Cache-read tokens | 16,313,980 | 15,411,834 | −5.5 % |
| Assistant turns | 133 | **106** | −20.3 % |
| Tool calls | 172 | **140** | −18.6 % |
| Reasoning chars (parts) | 382,503 | **165,927** | **−56.6 %** |
| Compaction | 1 (at ~223K, ~12 min) | **0** | — |

The cut is almost entirely in thinking: reasoning text −57 %, final answer text similar, tool calls −19 %.
No context compaction happened (the session never reached the limit), saving the ~12 min Qwen4 spent
on compaction.

## Time split — prefill vs decode vs tools (same method as the Qwen4 report)

Method: active wall = session span; in-request time = union of gateway job intervals; tools/overhead =
gaps between them; decode = opencode output tokens ÷ measured decode rate; prefill = in-request − decode.

| | Qwen4 Q4_K_M | **ThinkingCap Q4_K_M** |
|---|---:|---:|
| Active wall | 9,201 s (153 min) | **5,374 s (89.6 min)** |
| In LLM requests | 8,790 s (95.5 %) | **5,289 s (98.4 %)** |
| **Prefill (prompt processing)** | **28 min (18 %)** | **22 min (25 %)** |
| **Decode (generation)** | **118 min (77 %)** | **66 min (74 %)** |
| Tools + opencode overhead (gaps) | 412 s (4.5 %) | 85 s (1.6 %) |

## Quality / validation

| Check | Result |
|---|---|
| `cargo test -p llmnpu-gguf` | **14 passed** (+ 1 integration CLI parity passed) |
| `cargo test -p llmnpu-panel` | **10 passed** |
| `clippy -p llmnpu-gguf -p llmnpu-panel --all-targets -- -D warnings` | clean |
| `cargo fmt --check` / `cargo build --release` | clean / built |
| External oracle eval (`m4p2_eval.py` candidate :8191 vs production :8188, 127 checks) | **122 passed, 5 failed** — all 5 on the ThinkingCap model only (see below) |
| Python-reference parity harness (`panel-rs/tests/parity_check.py` 8190 vs 8191) | **84 passed, 0 failed** |
| Candidate's own ground-truth harness (imports `panel.py`, agent-reported) | 142 / 142 |
| GGUF CLI parity vs production binary (all local GGUFs) | **23 / 23 identical** |

### The 5 oracle mismatches — explained (known hotfix, not a port defect)

All 5 are the ThinkingCap model rows (`/api/status.models` `default_ctx` + 4× `/api/ctx/estimate`):
- production panel (oracle, :8188) carries the local tuning entry added this morning for the ThinkingCap
  lane: `thinkingcap-qwen4` → `default_ctx` 131072, CPU tuning f16 KV (`kv_cpu_label` `f16`);
- the benchmark reference (`panel/panel.py` in the baseline tree) and the candidate port have no such
  entry → `default_ctx` 16384, `kv_cpu_label` `q8_0` (the candidate matches the reference exactly — the
  parity harness checks it 84/84).

Excluding that one model, the oracle matches 122/122. The agent documented and excepted this in
`parity_check.py` (its "ThinkingCap hotfix" deviation note).

Other agent-noted deviations (same class as Qwen4): 409 "is still downloading" path unit-tested only
(no partial models on disk); checked i64 KV arithmetic (pathological metadata only); catalog computed
per request (no TTL cache; values identical).

## Verdict

**Big win — keep ThinkingCap as the Qwen4-class local coding model.**
- Wall time **−41.6 %** (2 h 33 min → 1 h 30 min), output tokens **−47.4 %**, reasoning text **−56.6 %**,
  no compaction; decode rate 9.7 % lower (MTP acceptance 72.6 % vs stock sidecar ~83 % short) but dwarfed
  by the token reduction.
- Quality: tests/clippy/fmt/build clean, 84/84 parity, 23/23 CLI, oracle 122/122 outside the
  known ThinkingCap hotfix rows; agent solved the task in 106 turns / 56 edits across 18 files.
- Next: make ThinkingCap the default Qwen4-class opencode model (or keep both entries side by side;
  user decision), keep the tuning entry in the panel; restore the production NemoChonk lane after the
  option-C run.

## Artifacts

- `session_stats.json` (`thinkingcap_session_stats.json`), `thinkingcap_session.log` (full opencode log)
- `eval_thinkingcap.txt`, `eval_result_thinkingcap.txt`, `parity_check_thinkingcap.txt`,
  `test_gguf_thinkingcap.txt`, `test_panel_thinkingcap.txt`, `clippy_thinkingcap.txt`,
  `build_thinkingcap.txt`
- `m4p2_thinkingcap.patch` (16 files vs baseline), `m4p2_thinkingcap_sources.tar.gz`
- `prompt_m4p2_thinkingcap.txt`, `thinkingcap_short.jsonl` (smoke bench row)

## Option C (Qwen4 + NPU decision-assist) M4p2 — in progress

Launched 12:37 in `/home/fabien/llmnpu-m4p2-c` (pristine baseline copy + `.opencode/plugins/npu-assist/`,
`prompt_m4p2_c.txt`), Qwen4-35B-A3B lane same tuning/ctx 262144, session
`ses_d3942d432ffew6jMsAb7N5Mn51`; artifacts to be added here when it finishes.
