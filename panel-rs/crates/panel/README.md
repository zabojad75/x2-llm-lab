# llmnpu-panel (Rust port of panel/panel.py)

Phase B of the NemoChonk/vast.ai + Python→Rust plan. axum + tokio, single
binary, binds 127.0.0.1 only, same security model as panel.py.

## Status — M4 + M5 complete

| Area | State |
|---|---|
| `/panel`, `/healthz`, DNS-rebinding Host guard, write guard (`POST + X-LLMNPU: 1`) | ✅ |
| Catch-all streaming reverse proxy to Open WebUI `:3000`, `/ws/{*path}` bridge | ✅ |
| `/api/status` — live poller: lanes `gpu`/`cpu`/`npu`/`stt`, model/ctx/tokens, log tails, RAM/WS/private memory, OpenCode sync state, model catalog, job cards | ✅ |
| `/api/jobs/history` archive aggregation | ✅ |
| `/api/ctx/estimate` (GGUF derived metadata cached by path+mtime) | ✅ |
| Model catalog (`models.rs` equivalent: shards, `.part`, sidecars, expected sizes) | ✅ |
| `/api/gpu/{start,stop,restart}`, `/api/cpu/{start,stop,restart}` — validation, mutual exclusion, port-scoped kill, launcher `.bat`, OpenCode context sync | ✅ |
| `/api/models/delete`, `/api/decide/start`, `/api/npu/{start,stop,restart}`, `/api/stt/{start,stop,restart}` | ✅ |
| Job registry: `/api/jobs`, `/api/jobs/{jid}/cancel`, `/api/download`, `/api/quantize`, `/api/npu/pull` | ✅ |
| `/api/logs/{which}`, `/api/quantize/targets` | ✅ |

## Run

```bash
cd panel-rs && cargo build --release
LLMNPU_ROOT=~/llmnpu LLMNPU_PANEL_PORT=8188 ./target/release/llmnpu-panel
# -> http://localhost:8188/panel
```

Env: `LLMNPU_ROOT` (default `~/llmnpu`), `LLMNPU_WIN_ROOT` (auto-detected from
`/mnt/c/Users/*/llmnpu`), `LLMNPU_PANEL_PORT` (8188), `LLMNPU_WEBUI_PORT`
(3000), `LLMNPU_GPU_PORT` (8081), `LLMNPU_CPU_PORT` (8082),
`LLMNPU_NPU_PORT` (18181), `OPENCODE_CONFIG` (default
`~/.config/opencode/opencode.jsonc`).

## Validation

```bash
python3 panel-rs/tests/parity_check.py 8188 8190   # side-by-side mode
# 116 passed, 0 failed (2026-12-28)
```

Covers: static HTML, `/api/status` shape + live lane fields + models, all
`/api/ctx/estimate` models and errors, jobs history, logs, quantize targets,
host/write guards, safe validation probes for every lifecycle/download route,
GET-on-POST proxy fallthrough, reverse-proxy body identity, and WebUI namespace
host-guard behavior.

Unit/integration tests: `cargo test -p llmnpu-gguf -p llmnpu-panel`
(11 GGUF unit + 2 integration, 8 panel tests incl. catalog, estimate, OpenCode
context sync, job spawn/log/cancel).

Acceptance (`benchmarks/nemochonk_local_2026-12-28/m5_acceptance.json`):

- `/api/status` p95: Python 1.75 ms → Rust **1.55 ms**
- `/api/ctx/estimate` p95: Python 15.8 ms → Rust **5.67 ms** (cached GGUF metadata)
- `/api/jobs` p95: Python 0.79 ms → Rust **0.33 ms**
- `/panel` p95: Python 0.61 ms → Rust **0.26 ms**
- 60 s soak, 228 requests each: **0 failures**, Rust RSS stable (~168 MB);
  Python RSS ~82 MB (Rust still uses more RSS than Python — not a memory win)
- CPU stop/start/restart verified end-to-end against the real llama-server
  (Q2_K_XL, 262144 ctx).

## Known deviations

- GET on a panel POST-only route falls through to the WebUI proxy like FastAPI's
  catch-all, but still passes the host-guard middleware (FastAPI's proxy route
  has no guard) — only affects foreign-Host requests to that exact path.
- `tok_per_s`/`busy_s` rounding uses CPython-equivalent decimal rounding.
- JSON key ordering/exponent spelling is serializer-dependent; parity compares
  semantics.
- Rust panel RSS is higher than Python (~158–168 MB vs ~82 MB); latency and
  stability are improved. Full 30-minute soak is not run in CI; a 60 s soak
  passes with flat RSS.
