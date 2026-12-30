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

## Option C (Qwen4 + NPU decision-assist) M4p2 — same task, same day

Date: 2026-12-30 · Repo: `/home/fabien/llmnpu-m4p2-c` (pristine baseline copy + project-local plugin
`.opencode/plugins/npu-assist/index.ts`, `prompt_m4p2_c.txt`)
Session: `ses_d3942d432ffew6jMsAb7N5Mn51` — "Qwen4+NPU-assist local M4p2: model catalog + ctx"
Model: stock `Qwen4-35B-A3B` Q4_K_M (ggml-org, 3 shards) + stock MTP sidecar, CPU lane :8082 via the
Rust panel, ctx 262144, `-t 16 -ctk f16 -ctv f16 -np 1`, build b13729-e555b548a.

**Plugin**: on the opencode V2 `session.hook("context")` (agent loop, before model dispatch), when the
last message is a tool result: builds a compact state (task + last tool call/result + last reasoning,
truncated), POSTs to the GenieX NPU decide lane (`LiquidAI/d1-2B-GGUF:Q4_0`, Hexagon NPU,
`:8080/v1/decisions`) three choice questions (`step` proceed/revise/backtrack, `done` continue/finish,
`conf` high/medium/low), and appends a tail-only `[npu-decision-assist]` stats note as a new user
message (keeps llama-server prefix KV reuse). No tev escalation; trigger is deterministic (Qwen does
not ask). 53 injections, 0 errors, 13.2 s total (median 186 ms). Verdicts: `step=proceed` 50/53,
`revise` 3/53; `done=finish` never exceeded 0.22 (median 0.04) — the gain is decisiveness/pacing, not
early-stopping.

### 3-way comparison — same M4p2 task, same Qwen4 base

| Metric | Stock Qwen4 | ThinkingCap Qwen4 | **Qwen4 + NPU-assist** |
|---|---:|---:|---:|
| Wall time | 2 h 33 min 21 s (9,201 s) | 1 h 29 min 34 s (5,374 s) | **1 h 18 min 37 s (4,717 s)** |
| Δ wall | — | −41.6 % | **−48.7 %** |
| Output tokens | 197,956 | 104,048 (−47.4 %) | **71,488 (−63.9 %)** |
| Input tokens | 161,469 | 124,183 | 182,358 |
| Cache-read tokens | 16,313,980 | 15,411,834 | 6,404,695 |
| Assistant turns | 133 | 106 | **55** |
| Tool calls | 172 | 140 | **82** |
| Reasoning chars | 382,503 | 165,927 (−56.6 %) | **143,253 (−62.6 %)** |
| Compaction | 1 (~12 min) | 0 | **0** |
| Decode median (n) | 29.05 (123) | 26.24 (92) | **29.23 (34)** |
| Prefill median (n) | 78.86 (123) | 78.84 (92) | **79.80 (34)** |

Time split (same method): active wall 4,717 s; in LLM requests 4,647 s (98.5 %); **decode 43 min
(55 %)**, **prefill 34 min (44 %)**, tools + opencode overhead 70 s (1.5 %). (C made fewer but longer
prefill passes; total in-request time is far lower than Qwen4's 146.5 min.)

### Quality / validation (C)

| Check | Result |
|---|---|
| `cargo test -p llmnpu-gguf` | **11 passed** (+ 2 integration passed: parity + derived test) |
| `cargo test -p llmnpu-panel` | **6 passed** |
| clippy / fmt / build release | clean / clean / built |
| External oracle eval (m4p2_eval.py, 127 checks) | **122 passed, 5 failed** — the same 5 ThinkingCap-model rows (production tuning drift, not the port) |
| Parity harness (`parity_check.py` 8190 vs 8191) | **64 passed, 0 failed** |
| GGUF CLI parity vs production binary | **23 / 23 identical** |
| Patch | `m4p2_c.patch` — 17 files (same deliverables as Qwen4/TC: derived.rs, catalog.rs, estimate.rs, api route, tests, parity sections) |

Noted deviations (agent): production `thinkingcap-qwen4` tuning drift (intentional, documented);
GGUF v1/v2 count parsing fixed (robustness; v3/CLI unchanged); derived-metadata cache by (len, mtime)
instead of permanent per-path; float elements inside `head_count_kv` → unknown vs float (synthetic);
duplicate query keys first-vs-last (no real-world impact); catalog computed per request. The candidate
added fewer unit tests (11+2 gguf, 6 panel vs 13+1+15 for Qwen4) and a shorter parity extension (64
checks vs 84/107) — all deliverables validated by the oracle/CLI checks.

### Caveats (both B and C)

- n = 1 run per arm; task-level variance is not measured. The smoke pair (n=1 each) suggested −40 %
  tokens for C, and here it was −64 %.
- C's injected note includes a guidance sentence ("if step=proceed is high-confidence, act on your
  current plan…") and the stats were mostly uninformative (`proceed`/`continue`): an ablation
  (guidance-only vs stats-only vs both) would separate the effect of the statistics from the
  instruction. The plugin also adds an extra user message per decision point (small prefill cost).
- B's decode rate is ~10 % lower (MTP acceptance 72.6 %) but token savings dominate; B is a drop-in
  model swap (no plugin), C keeps stock Qwen4 weights and needs the NPU lane up.
- Both beat stock Qwen4 on wall and tokens with equal validated quality on this task; C was faster
  in this single run (78.6 vs 89.6 min, 71.5K vs 104K tokens, 55 vs 106 turns). They can stack
  (ThinkingCap + NPU-assist) — untested.

### Files (C)

`c_session_stats.json`, `c_session.log`, `c_npu_assist.log`, `eval_c.txt`, `eval_result_c.txt`,
`parity_check_c.txt`, `test_gguf_c.txt`, `test_panel_c.txt`, `clippy_c.txt`, `build_c.txt`,
`m4p2_c.patch`, `m4p2_c_sources.tar.gz`, `prompt_m4p2_c.txt`
Plugin: `smoke_c1/npu-assist-plugin.ts` (identical copy in `/home/fabien/llmnpu-m4p2-c/.opencode/plugins/npu-assist/index.ts`)

### End state

Production CPU lane restored: **NemoChonk `UD-Q2_K_XL` @262144, b13729-e555b548a, MTP n=3 sidecar**;
GPU off, NPU/STT/decide up. Panel keeps the `thinkingcap-qwen4` tuning entry (committed `6e61dc9`);
opencode config keeps both `Qwen4-35B-A3B` and `ThinkingCap-Qwen4-35B-A3B` entries.

---

## Ablation: does the NPU statistic matter, or just the "be decisive" sentence? (smoke C1, 4 arms)

Same smoke task (`smoke_c1`), stock Qwen4 lane, fresh workspace per arm:
- **guidance-only**: no NPU call; injects only the decisive instruction ("act on your current plan
  without re-examining alternatives; if the task looks complete, stop working and give the final
  answer now") at each tool-result decision point (6 injections);
- **stats-only**: same NPU `d1-2B` decide call as C, but the note carries only the three probability
  lines + "You may use them as additional evidence." (no directive) (5 injections);
- **both** = the original C plugin (9 injections).

| Arm (n=1 each) | Wall | Out tokens | Reasoning chars | Turns / tools | Oracle |
|---|---:|---:|---:|---:|---|
| Baseline | 1,452 s | 41,659 | 108,111 | 19 / 20 | PASS |
| Guidance-only | 1,309 s (−10 %) | 34,181 (−18 %) | 97,397 (−10 %) | 8 / 8 | PASS |
| **Stats-only** | **915 s (−37 %)** | **25,104 (−40 %)** | 65,713 (−39 %) | 7 / 6 | PASS |
| Both (C) | 1,053 s (−27 %) | 24,861 (−40 %) | 55,069 (−49 %) | 10 / 13 | PASS |

**Verdict**: the calibrated NPU probabilities do the work; the prose instruction alone gives only
−18 % tokens / −10 % reasoning. Stats-only matches the full arm at equal quality — the operational
plugin should use the neutral stats-only note (drops the directive, safer against suppressing
needed revisions).

Artifacts: `smoke_c1/` (`npu-assist-plugin-guidance.ts`, `npu-assist-plugin-stats.ts`,
`npu_assist_ablation.log`, `smoke-c-{guidance,stats}.log`, `smoke-c-stats-{baseline,assist}.json`).

## Stack test: ThinkingCap + NPU-assist on M4p2 — aborted at 45 min (clearly counterproductive)

Session `ses_d38b1d5e6ffenrb6Z5oqRUMgeG` in `/home/fabien/llmnpu-m4p2-bc` (ThinkingCap Q4_K_M lane +
the same "both" plugin; 19 injections, 0 errors).

- At **t+45 min**: 21 turns / 31 tools / **1 edit (2 files)**, 35,440 output tokens, 102K reasoning
  chars — well behind both single arms at that mark (ThinkingCap alone: ~45 turns / 59 tools /
  9 edits / 45K tokens; Qwen4+assist: 28 turns / 42 tools / 6 edits / 31K tokens).
- It hit the **16,384-token output cap** once (~24–31 min, a single 16K completion = 8 min) and had a
  second 12,743-token turn.
- Mechanism visible in the plugin log + session text: `d1-2B` returned **mixed signals**
  (`step=revise 0.46 / backtrack 0.40 / proceed 0.14`) and the model spent its turn arguing with
  them ("mixed signals… what's worth revising? I've already…"). In the C run the verdicts were
  almost always `proceed` (50/53), so no conflict arose; with ThinkingCap the stats were more
  uncertain and the note *added* deliberation instead of removing it.
- Conclusion: **do not stack**. For the operational plugin: only inject when the statistic is
  decisive (confidence gate, e.g. top `step` ≥ 0.6) and use the neutral stats-only note — an
  uncertain "revise" signal is worse than none.

Artifacts: `bc_session.log`, `bc_session_stats_aborted.json`, `bc_npu_assist.log`, `bc_monitor.log`.

## Glimmer + operational plugin (stats-only + gate) — aborted at 73 min (partial verdict)

Session `ses_d388750c5ffeuSLXO3Vm8LqRM1` in `/home/fabien/llmnpu-m4p2-glimmer-c`, Glimmer UD-Q4_K_XL
lane (manual `--alias muse-glimmer-30b`, `-t 18 -ctk q8_0 -ctv q8_0 -np 1`, ctx 262144, no drafter),
operational plugin (stats-only, gate 0.6).

- Yesterday (no plugin): froze at 9 turns / 25 tools from t+35 on into one 33+ min reasoning turn,
  killed at 66 min with **0 edits**.
- Today (plugin): **no hard stall** — at t+73 min: 18 turns / 32 tools / 8,589 output tokens,
  reasoning 21,609 chars, still advancing (last update 25 s ago), plugin 6 injected / 12 skipped.
  But **0 edits** after 73 min (~2 tok/s effective at xhigh + growing prefill) → still impracticable
  for M4p2. The plugin seems to break the freeze but Glimmer at default xhigh effort remains too slow;
  a real Glimmer trial would need lower reasoning effort.
- Artifacts: `glimmer_c_session.log`, `glimmer_c_session_stats_aborted.json`,
  `glimmer_c_npu_assist.log`, `glimmer_c_monitor.log`.

## Variance repeat (smoke C1, operational plugin: stats-only + gate)

| Arm | Wall | Out tokens | Reasoning chars | Turns / tools | Oracle |
|---|---:|---:|---:|---:|---|
| Baseline (n=1) | 1,452 s | 41,659 | 108,111 | 19 / 20 | PASS |
| Stats-only run 1 (no gate) | 915 s (−37 %) | 25,104 (−40 %) | 65,713 | 7 / 6 | PASS |
| Stats-only run 2 (gated: 7 injected / 10 skipped) | 1,359 s (−6 %) | 30,074 (−28 %) | 94,558 | 18 / 21 | PASS |
| Both (C) | 1,053 s (−27 %) | 24,861 (−40 %) | 55,069 | 10 / 13 | PASS |

Variance is real: the two stats-only runs are −40 % and −28 % output tokens (both positive, mean
−34 %), wall −37 % and −6 % (mean −22 %). The direction holds, the magnitude varies. Baseline has
only n=1, so treat the percentages as indicative.

## Wrong-first-plan probe (bugfix C1, Python "trap" task)

Tiny task where the visible test passes with a naive fix but `ISSUE.md` requires last-wins dedupe
(hidden oracle checks last-wins, last-occurrence order, mixed duplicates, visible cases).

| Arm | Wall | Out tokens | Reasoning chars | Oracle (6 checks) |
|---|---:|---:|---:|---|
| Baseline | 82 s | 2,320 | 4,496 | **6/6 PASS** |
| Assist (stats-only + gate: 4 injected / 4 skipped) | 157 s | 3,713 | 9,582 | **6/6 PASS** |

Both read the spec and implemented last-wins; the assist did not trigger premature "done" (quality held),
but on a trivial 80 s task the injected notes added overhead (~2× wall, reasoning 4.5K→9.6K chars) —
the assist is a win on long tasks, neutral-to-costly on tiny ones. (n=1.)

Artifacts: `bugfix_c_*.log` copied into this folder.
