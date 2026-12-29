# Phase 0 — CPU lane re-validation on Unsloth llama.cpp b13729 + NemoChonk MTP retest

Date: 2026-12-29 · Repo: `~/llmnpu` · Plan: `~/.opencode/plan/bigmoe-validation.md`

## Why

Unsloth Desktop's 2026-12-29 update (09:09 UTC) replaced the prebuilt llama.cpp the
Rust panel's CPU lane spawns (`%USERPROFILE%\.unsloth\llama.cpp\build\bin\Release\llama-server.exe`)
with **b13729-mix-2232914** (upstream b13729, commit `e555b548a`, released Dec 28).
Production was cut over on the previous build on Dec 28 — re-validate and check whether the
upstream NemoChonk work that landed since (recurrent rollback #35206, MTP #35052) revives the
MTP sidecar that was rejected on Dec 22 (acceptance 0.68, net loss).

## Environment

- Snapdragon X2 Elite Extreme (48 GB; Windows 11 ARM64), WSL2 Ubuntu ARM64
- Rust panel `llmnpu-panel` serving `:8188`; Rust bench `llmnpu-bench` (M1)
- CPU lane via panel launcher: `-t 10 -tb 18 -ctk q8_0 -ctv q8_0 -np 1`, ctx 262144, single slot
- Model: `NemoChonk-Nano-95B-A7B-Preview-UD-Q2_K_XL.gguf` (38,325,811,744 B), alias
  `NemoChonk-Nano-95B-A7B-Preview-UD`
- Server `/props`: `build_info: b13729-e555b548a`, `model_ftype: Q2_K - Medium`
- Memory: NPU lane (`geniex serve :18181`, Qwen3-8B W4A16 resident 7.4 GB, keepalive 999999) was
  stopped for the bench and restarted afterwards. `common_fit_skip_repack` at load:
  35,335 MiB available vs 35,691 MiB model (Dec 28: 31,110 MiB) → weights stay mmap'd from file.
  Decode runs therefore page from the file on both days; no repack difference to attribute.

## Results

| Run | Config | Prompt tokens | Decode t/s | Prefill t/s | Draft acceptance |
|---|---|---:|---:|---:|---|
| `q2xl_b13729_short.jsonl` | no-MTP | 530 | **15.37** | 23.80 | — |
| `q2xl_b13729_long.jsonl` | no-MTP | 16,910 | **13.26** *(317 tok)* | **43.21** | — |
| `q2xl_b13729_short_mtp_n2.jsonl` | MTP `--spec-draft-n-max 2` | 530 | 15.43 | 18.92 | 0.721 (189/262), mean 2.24 |
| `q2xl_b13729_short_mtp_n3.jsonl` | MTP `--spec-draft-n-max 3` | 530 | **17.19** | 22.83 | **0.749** (230/307), mean 2.74 |

Dec 28 baseline (50 gateway jobs, `xl_256k/session_stats.json`): decode median **13.70**
(min 0.94, max 16.91), prefill median **27.66** (min 19.72, max 49.32).
Long prompt took 391 s prefill — steady-state **43.2 t/s**, at the top of the baseline
distribution; the 530-token short prompt's 23.8 t/s is cold-start dominated (first request
after load).

### Gate outcomes

1. **b13729 baseline gate — PASS.** Decode 15.37 (short) / 13.26 (long) vs 13.70 median → within
   the baseline distribution, no regression. Prefill 43.21 steady-state (long) vs 27.66 median —
   no regression (the short-prompt 23.8 number is a cold-start sample inside the baseline's own
   19.7–49.3 range). Single-slot timing identical to yesterday's model config (same tuning flags).
2. **MTP gate — PASS at n=3, reject at n=2.** Gate: keep only if server-eval t/s > no-MTP by >5%.
   - n=3: 17.19 vs 15.37 = **+11.8%** decode, acceptance 0.749, mean draft len 2.74 → **KEEP**.
   - n=2: 15.43 vs 15.37 = +0.4% → no gain (acceptance 0.721, mean len 2.24) → reject that knob.
   - Prefill unchanged by MTP (23.2 s vs 22.3 s short — same).
   - Reverses the Dec 22 rejection (acceptance 0.68, net loss on the then-current build /
     IQ2_XXS-era test). On b13729 with Q2_K_XL the n=3 panel default clears the bar.

## Sidecar naming (needed for the Rust panel to auto-arm it)

HF publishes `mtp-NemoChonk-Nano-95B-A7B-Preview-Q8_0.gguf` (3,530,492,736 B,
sha256 `634a6f417421b99bc16e02e1844e55b352406de3adbbd84e4df6fbb536ba69ce`).
The Rust panel's `catalog::mtp_sidecar` looks for `mtp-<model_base>-*.gguf` where
`model_base("NemoChonk-…-Preview-UD-Q2_K_XL.gguf") = "NemoChonk-Nano-95B-A7B-Preview-UD"`
(the quant suffix is stripped, the `-UD` token stays). So the local file was renamed
(sha-verified) to **`mtp-NemoChonk-Nano-95B-A7B-Preview-UD-Q8_0.gguf`**; symlinked into the WSL
`models/` dir too. The panel launcher then appends
`-md "…\mtp-NemoChonk-Nano-95B-A7B-Preview-UD-Q8_0.gguf" --spec-type draft-mtp --spec-draft-n-max 3 --spec-draft-p-min 0.6`.

## Bug found and fixed during implementation (Rust panel only)

`panel-rs/crates/panel/src/process.rs` `NPU_SCOPE_PS` matched geniex processes on
`llmnpu.geniex.engines`, but `scripts/serve_npu.bat` now uses
`--data-dir "%BASE%\geniex\models\geniex"` → **NPU stop did nothing** (state stuck
"stopping…", geniex kept 7.4 GB). Fixed to `llmnpu.geniex.(engines|models)` (matches both
layouts; still excludes the decide lane `:18182`, which has no `--data-dir`).
The Python `panel/panel.py` leftover was left untouched per user direction.

Verification:
- `cargo test -p llmnpu-panel`: **8 passed, 0 failed**
- `cargo clippy -p llmnpu-panel --all-targets -- -D warnings`: clean
- `cargo fmt -p llmnpu-panel -- --check`: clean
- `cargo build --release`: passed (new `llmnpu-panel`, served `:8188`)
- Live cycle on the Rust panel: `/api/npu/start` → geniex up (:18181 200); `/api/npu/stop` →
  scope-match count 1 → 0 within 2 s, state resolves (was stuck before); `/api/npu/start` restored.
- CPU lane `:8082` restarted via panel with sidecar present → launcher carries MTP n=3 args,
  `/props` `build_info: b13729-e555b548a`, alias + ctx 262144 as before.

## Housekeeping

- `scripts/windows/unsloth_serve.bat` (+ Windows copy `C:\Users\fabie\llmnpu\scripts\unsloth_serve.bat`):
  stale build comment `b13099` → `b13729`.

## Artifacts

- `q2xl_b13729_short.jsonl`, `q2xl_b13729_long.jsonl` (no-MTP baseline on b13729)
- `q2xl_b13729_short_mtp_n3.jsonl`, `q2xl_b13729_short_mtp_n2.jsonl` (MTP A/B)
- Server logs: `C:\Users\fabie\llmnpu\logs\cpu_server.log` (n=3 run, acceptance line),
  `cpu_server_mtp_n2.log` (n=2 run)

## Next

Phase 1 — BigMoeOnEdge v0.60.0 trial (`bmoe-cli-v0.60.0-windows-arm64.zip`, plain not `-npu`).
