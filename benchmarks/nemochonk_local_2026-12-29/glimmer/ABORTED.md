# Glimmer M4p2 session — aborted (2026-12-29)

- Model/lane: `Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf` on the CPU lane (b13729), alias
  `muse-glimmer-30b`, ctx 262144, `-t 18 -ctk q8_0 -ctv q8_0 -np 1`, no drafter.
- Quant bench before the session (llama-bench, `-t 18 -p 512 -n 128`, see
  `../glimmer_quant_bench.txt`): UD-Q4_K_XL **pp512 53.30 / tg128 9.13 t/s**, vs UD-Q2_K_XL
  7.42 / 5.36 and Ora 3.1bpw 7.86 / 4.96.
- Session `ses_d3df9ff2affe42J7FraIdJQ0ac` — "Glimmer local M4p2: model catalog + ctx"
  (same M4p2 prompt/baseline as the NemoChonk XL/IQ2 and Qwen4 runs).
- **Stopped at 15:43 after 65 min**: 9 assistant turns, 25 tool calls, 2,154 output tokens
  completed, **no file edits** (diff vs baseline empty). Aborted while stuck in one single
  reasoning turn — 33+ min, 8,397 tokens generated in-flight at 4.59 t/s (Muse Glimmer 1.5
  defaults to `xhigh` reasoning effort per the model card).

## Speed measured in the session (timed jobs: n=2 only; rest untimed)

- decode median 7.92 t/s (7.89–7.96), prefill median 42.61 t/s (41.18–44.03) at small context.
- **Degrades with context** (dense 30B with 13 full-attention layers of 52; sliding window 2048
  on the rest) — server log over the session:
  - start (7.6K prompt): pp 47.6 / tg 7.8–8.0 t/s
  - ~3.9K prompt: pp 42.6 / tg 7.4
  - ~14.6K prompt: pp 37.6 / tg 6.4
  - ~12.4K prompt: pp 28.8 / tg 5.2
  - ctx ~79K: pp 26–32 / tg 4.6–5.2
  (Contrast the hybrid Qwen4/NemoChonk runs: prefill/decode rates flat with context.)
- Verdict: too slow for a long agent task at default effort; NemoChonk stays the local model
  (Qwen4 run already gave 0-fix quality at 2–3× per-token speed). Baseline tree
  `/home/fabien/llmnpu-m4p2-glimmer` remains for a re-run (e.g. with lower reasoning effort /
  on the bmoe Vulkan path if it ever becomes useful).

## Artifacts

- `session_stats_aborted.json`, `session.log` (opencode run log up to the kill)
