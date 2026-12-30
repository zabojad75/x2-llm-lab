# Smoke C1 — stock Qwen4 vs Qwen4 + NPU decision-assist (2026-12-30)

Small mini-M4p2 port task (port `reference/ref.py` duration parser/formatter to Rust + tests),
opencode v2.7.0, Qwen4-35B-A3B on the CPU lane (b13729, ctx 262144, `-t 16 -ctk f16 -ctv f16 -np 1`,
MTP sidecar), two pristine copies: `baseline/` (no plugin) and `assist/` (project-local plugin
`.opencode/plugins/npu-assist/index.ts`).

Plugin: on the V2 `context` session hook (the agent loop, before model dispatch), when the last
message is a tool result, builds a compact state (task + last action + tool result + last thoughts,
~300 chars in the smoke) and asks the GenieX NPU decide lane (`LiquidAI/d1-2B-GGUF:Q4_0` on the
Hexagon, `:8080/v1/decisions`) three choice questions `step` (proceed/revise/backtrack), `done`
(continue/finish), `conf` (high/medium/low), then appends a tail-only `[npu-decision-assist]` stats
note as a user message (preserves llama-server prefix KV reuse). No tev escalation; Qwen does not
decide to ask — the trigger is deterministic.

| Metric | Baseline | Assist | Delta |
|---|---:|---:|---:|
| Output tokens (opencode DB) | 41,659 | 24,861 | −40.3 % |
| Reasoning chars (parts) | 108,111 | 55,069 | −49.0 % |
| Final text chars | 2,845 | 3,254 | +14 % |
| Assistant turns | 19 | 10 | −47 % |
| Tool calls | 20 | 13 | −35 % |
| Wall time | 1,452 s | 1,053 s | −27.5 % |
| Hidden oracle (`oracle_parity.rs`, 17 cases) | PASS | PASS | — |
| Internal unit tests | 14 pass | 13 pass | — |
| NPU injections | — | 9 (2.2 s total, median 184 ms) | — |

Baseline hit the 16,384-token output cap twice (32.8K tokens, 77 % of its wall); assist max single
turn 14,058. Caveats: n=1 per arm, small task, the note includes a guidance sentence, and d1-2B was
mail-triage-trained (`done=finish` never reached high confidence in the smoke).

Files: `prompt.txt`, `ref.py`, `oracle_parity.rs`, `npu-assist-plugin.ts`, `npu_assist_smoke_c1.log`,
`smoke-c-stats-{baseline,assist}.json`, `smoke-c-{baseline,assist}.log`.
