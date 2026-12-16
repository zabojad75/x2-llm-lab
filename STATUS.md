# Session status — LLM NPU/GPU optimization on Snapdragon X2 Elite Zenbook
Date: 2026-09-03

## What's done

### Phase 0 — Inventory + baselines (COMPLETE)
- Machine: Snapdragon X2 Elite Extreme, Hexagon NPU driver 30.0.220.11010 (present, started),
  Adreno X2-90 GPU, 48GB RAM, ~740GB free on C:
- Ollama 0.33.2 with 5 models: qwen2.5-coder:1.5b, qwen3:8b, mistral-nemo:12b, gpt-oss:20b, qwen3-coder:30b
- CPU-only baselines captured (ollama_baseline.jsonl + logs/baseline.out):
  | Model            | 8K ctx t/s | 32K ctx t/s |
  |------------------|-----------|-------------|
  | qwen2.5-coder 1.5b| 90.7     | 94.6        |
  | qwen3 8b         | 21.0      | 19.5        |
  | mistral-nemo 12b | 13.5      | 13.4        |
  | gpt-oss 20b      | 7.9       | 7.7         |
  | qwen3-coder 30b  | 16.6      | 30.1 (warm) |

### Phase 1a — Adreno OpenCL backend (BUILD COMPLETE, benchmark 3/5 models)
Windows tools installed: Git arm64, CMake 4.4.3, LLVM 22.1.8, VS BuildTools 2022 + ARM64 MSVC,
Python 3.12 arm64, Adreno OpenCL SDK 2.3.2 (C:\Qualcomm\OpenCL_SDK\2.3.2)
- llama.cpp cloned to C:\Users\fabie\llmnpu\llama.cpp, built with GGML_OPENCL=ON (BUILD_OK)
- Installed to C:\Users\fabie\llmnpu\pkg-opencl (llama-bench, llama-cli, llama-server, ...)
- Build script: scripts/build_opencl.bat (had to add -lmsvcrt -lucrt -loldnames to
  CMAKE_*_STANDARD_LIBRARIES because CMake's Windows-Clang rule uses -nostdlib)

Benchmark results so far (llama-bench, -p 128 -n 64, Q4_0 except qwen3=Q5_0):
| Model           | CPU pp128 | GPU pp128 | CPU tg64 | GPU tg64 |
|-----------------|-----------|-----------|----------|----------|
| qwen2.5-coder 1.5b| 795    | 1010 (+27%) | 74.3   | 57.0 (-23%) |
| qwen3 8b (Q5_0) | 44.0      | 166.6 (+279%) | 7.1   | 13.5 (+90%) |
| gpt-oss 20b     | 112.9     | 403.0 (+257%) | 29.8  | 39.3 (+32%) |

KEY INSIGHT: Adreno GPU is a BIG win for 8B+ models (prompt processing 3-4x,
token gen up to 2x). Only the tiny 1.5B is slightly slower on GPU for tgen.

## In progress / pending (NEXT SESSION)
1. 30B download at ~73% (12.7/17.4 GB) — resume if needed:
   curl -C - -o .../qwen3-coder-30b-Q4_0.gguf <unsloth Qwen3-Coder-30B-A3B-Instruct-GGUF Q4_0 URL>
   (mistral-nemo-12b download is COMPLETE — 7094641792 bytes, needs benchmark)
2. Benchmark mistral-nemo-12b + qwen3-coder-30b: scripts/bench_1a.bat (edit paths) — CPU vs GPU -ngl 0/99
   - Try partial offload (-ngl 50%) for 30B since 17GB weights + KV on 12GB(?) shared GPU mem
   - Try --fit-target option
3. Context sweep on best configs (-c 4096/8192/16384/32768)
4. DECISION GATE: report GPU results to user; user decides on Secure Boot disable
   for Hexagon NPU backend (Phase 1b) — GPU results already look strong

## Important paths
- Models:        C:\Users\fabie\llmnpu\models (WSL: /mnt/c/Users/fabie/llmnpu/models)
- llama.cpp:     C:\Users\fabie\llmnpu\llama.cpp (build dir: build-opencl)
- Built package: C:\Users\fabie\llmnpu\pkg-opencl\bin (llama-bench, llama-server, ...)
- Scripts:       /home/fabien/llmnpu/scripts (bash, WSL side)
                 C:\Users\fabie\llmnpu\scripts (bat, Windows side)
- Logs:          /home/fabien/llmnpu/logs + C:\Users\fabie\llmnpu\logs
- Benchmarks:    /home/fabien/llmnpu/benchmarks + C:\Users\fabie\llmnpu\benchmarks

## How to run Windows benchmarks from WSL
/mnt/c/Windows/System32/cmd.exe /c "set PATH=C:\Users\fabie\llmnpu\pkg-opencl\bin;%PATH% && C:\Users\fabie\llmnpu\pkg-opencl\bin\llama-bench.exe -m C:\Users\fabie\llmnpu\models\<model>.gguf -p 128 -n 64 -r 3 -ngl <0|99>"

## Answer to original context-size question (confirmed by data)
Context stays the SAME (not less) — 32K works fine on CPU; GPU/NPU offload keeps
KV cache in shared 48GB DRAM. Static-shape NPU would pre-allocate fixed -c.
---

## Session 2 update (metered connection — NO downloads done)

### NPU benchmark via AnythingLLM's geniex (Qualcomm AI Hub W4A16 builds)
Data dir: C:\Users\fabie\AppData\Roaming\anythingllm-desktop\storage\models\geniex
geniex.exe: C:\Users\fabie\AppData\Roaming\anythingllm-desktop\storage\engines\geniex\geniex.exe
IMPORTANT: use --data-dir "...\storage\models\geniex" (not storage or storage\models)

Results (NPU = Hexagon HTP, W4A16 quant, ctx 4096):
| Model            | tgen t/s | ~1000-tok prefill (TTFT) |
|------------------|----------|--------------------------|
| Qwen3-8B W4A16   | 15.4-20.1 (median ~15.9) | 0.9-1.0 s => ~1000-1100 tok/s |
| Gemma-4-E4B W4A16| 17.0-17.7 | 1.0 s => ~1000 tok/s |

### llama.cpp GPU/CPU comparison (same machine, qwen3-8b Q5_0, ctx 4096)
| Test      | Adreno GPU (ngl 99) | CPU (ngl 0) | NPU (W4A16) |
|-----------|--------------------:|------------:|------------:|
| pp1024    | 261 t/s            | 20 t/s     | ~1000+ t/s (est from TTFT) |
| tg256     | 17.9 t/s           | 5.2 t/s    | 15.4-18.7 t/s |

### Conclusions
- NPU prefill is ~4x faster than Adreno GPU and ~50x faster than CPU (1000 vs 261 vs 20 t/s)
- Token generation is comparable between NPU (~15.9) and GPU (17.9): GPU slightly ahead on 8B,
  but NPU uses far less power. CPU is 3x slower than both.
- NPU context is FIXED at 4096 for these AI Hub builds (static shapes). llama.cpp GPU can go
  much higher (KV in shared DRAM). This is the NPU's main limitation.
- Gemma-4-E4B on NPU: 17 t/s tgen — solid, but no GGUF comparison available locally.

### Next session candidates
- Serve NPU models via `geniex serve` (OpenAI-compatible?) as the Phase 1c sidecar
- 12B mistral-nemo benchmark still pending (file complete: 7094641792 bytes)
- 30B download was ~73% complete; DO NOT resume on metered connection

---

## Session 3: opencode integration (GPU-accelerated LLM in opencode) — DONE

### What was built
- llama-server.exe (our GGML_OPENCL build) serves GGUFs on Adreno GPU,
  OpenAI-compatible API on port 8081 (0.0.0.0), 4 slots x 16384 ctx, -fa on.
- opencode (~/.config/opencode/opencode.jsonc) got a "llamacpp" provider
  (@ai-sdk/openai-compatible -> http://localhost:8081/v1) with 4 models:
  gpt-oss-20b, qwen3-8b, mistral-nemo-12b, qwen2.5-coder-1.5b.
- E2E verified: `opencode run --model llamacpp/gpt-oss-20b "..."` works
  (WSL mirrored networking -> localhost:8081 -> Windows server).
  Note: needs OPENCODE_APIKEY=dummy or any non-empty key in some shells.

### Usage
- Windows: C:\Users\fabie\llmnpu\scripts\serve_gpu.bat [20b|8b|12b|1.5b] [ctx]
  (default 20b, ctx 16384; stops previous instance first)
- Windows: stop_gpu.bat ; server log: C:\Users\fabie\llmnpu\logs\llama_server.log
- opencode: select model "llamacpp/gpt-oss-20b" etc. (TUI), or --model flag.
  For coding tasks prefer qwen3-8b / qwen2.5-coder-1.5b (gpt-oss-20b is strong too).

### Speeds (Adreno GPU, from bench_compare.log)
- gpt-oss-20b Q4_0: pp128 403 t/s, tg 39 t/s
- qwen3-8b Q5_0: pp1024 261 t/s, tg 17.9 t/s
- NPU (geniex, fixed ctx 4096): qwen3-8b tg ~16-19 t/s — ctx-capped alternative.

---

## Session 3 addendum: API verification of all 4 GPU models — DONE
All models verified end-to-end through llama-server's /v1/chat/completions API:
| Model                | API tgen (t/s) | llama-bench tgen | Note                    |
|----------------------|---------------:|-----------------:|-------------------------|
| gpt-oss-20b Q4_0     | 39.2           | 39.3             | 280-tok run, pp 34 t/s |
| qwen3-8b Q5_0        | 17.9 / 17.6    | 17.9             | 2 runs confirmed        |
| mistral-nemo-12b Q4_0| 13.3           | (n/a)            | 120-tok run             |
| qwen2.5-coder-1.5b   | 57.9           | 57.0             | 91-tok run              |
GPU util 96-98% during generation (powershell GPU Engine counter, scripts/gpu_watch.ps1).
Notes:
- serve_gpu.bat uses `ping -n 3` instead of `timeout` (timeout fails when run
  from WSL without a console: "Input redirection not supported").
- Idle server shows 0% GPU/CPU — not a hang, it sleeps between requests.
- gpt-oss-20b restored as the served default at session end.
- opencode E2E re-verified after restore ("FINAL-OK").

## status_gpu.bat (Session 3)
C:\Users\fabie\llmnpu\scripts\status_gpu.bat — prints loaded model + PID + start time
(equivalent from WSL: curl -s http://localhost:8081/v1/models | python3 -m json.tool)

## Session 4 — Open WebUI + NAT mode (2026-09-04)
- Open WebUI installed in WSL via uv (no sudo): ~/openwebui-venv (Python 3.12, ARM64)
- Mirrored networking REMOVED (host->WSL broken on this WSL build; hostAddressLoopback unsupported)
- .wslconfig now: networkingMode=NAT (backup of mirrored config: scripts\wslconfig.mirrored.bak)
- localhost:3000 from Windows WORKS via NAT localhostForwarding
- webui auto-detects llama-server: tries localhost:8081 then NAT gateway IP (openwebui.sh)
- opencode config patched: llamacpp baseURL -> gateway IP; fix_hostip.sh auto-patches on each start
- start_all.bat: GPU server (minimized) + 30B resume + webui + config fixup + browser
- geniex NPU backup verified independent of AnythingLLM (llmnpu\geniex\, 15GB + engine 258MB)
- Open WebUI chat test = browser only (API needs session cookie); /health 200 from Windows verified
- 30B: 14.33/17.38 GB, downloading (NAT mode, resumed)
- User question answered: llama-server console window must STAY OPEN (it is the server); now starts minimized

## Session 4 addendum (2026-09-04 evening)
- Root cause of "no models in webui": OpenWebUI persists connection in webui.db (env vars don't override);
  patched DB to gateway IP; openwebui.sh now auto-heals DB on every start
- llama-server was killed by Ollama/AnythingLLM uninstallers (user did NOT close the window)
- serve_gpu.bat: added --alias (clean model names) + 30b key
- Reboot procedure: double-click start_all.bat (fixes gateway IP everywhere, resumes download, opens browser)
- Uninstalled by user: Ollama + AnythingLLM (geniex NPU backup verified independent at llmnpu\geniex\)

## Session 5 — llmnpu Panel (one-page control center)
- Built llmnpu Panel (FastAPI :8188, 127.0.0.1-only): toolbar (GPU start/stop/model-switch
  with live model-dir scan + ctx selector, NPU toggle, downloads, quantize, geniex pull,
  jobs viewer) + Open WebUI reverse-proxied under /webui (same-origin iframe).
- Panel runs in openwebui venv; start_panel.sh; start_all.bat now opens :8188.
- Uncapped downloads: finish_30b.sh replaced resume_30b.sh (no rate limit, still
  resumable/retry). 30B finished downloading during session (17.38 GB complete).
- E2E verified: GPU model switch via panel API (qwen3-8b ⇄ gpt-oss-20b), panel download
  API (started+cancelled a duplicate 30B — original curl left running), NPU pull
  (qualcomm/Qwen3-0.6B:W4A16 — 754 MB at 15 MB/s, served + chat verified, "NPU-0.6B-OK").
- Gotchas hit: Popen(timeout=...) invalid → silent fail (removed); cwd='C:\' invalid from
  WSL (removed); panel bats must live on C: (cmd.exe can't run \\wsl paths via start);
  /proc-based GPU PID read replaces tasklist (which hung the status endpoint).
- llama-quantize REFUSES re-quantizing quantized GGUFs (q6_K tensors) — Adapt→GPU needs
  F16/BF16 sources; UI hint updated.
- Panel job registry is in-memory: panel restart wipes it (downloads auto-resume via
  curl -C -; finish_30b.sh self-heals independently).
- Models now: GPU 5 GGUFs (incl. 30B), NPU 3 (Qwen3-8B, Gemma-4-E4B, Qwen3-0.6B).

## Session 5 addendum — 30B complete + auth fixes
- qwen3-coder-30b-Q4_0.gguf download COMPLETE (17.38 GB, uncapped finish_30b.sh).
  Benchmark: 30.7 tok/s (MoE 3B-active) — FASTER than dense 8B. Verified in webui
  (model id qwen3-coder-30b) and opencode (llamacpp/qwen3-coder-30b, "30B-OPENCODE-OK").
- WEBUI_AUTH re-enabled (was False): user was silently attached to a generic account,
  couldn't access admin features (Ollama Cloud etc). Admin account renamed to
  local admin account (password redacted in this public copy), all 7 chats preserved.
- openwebui.sh rewritten: NAT mode = gateway-only (localhost fallback was poisoning
  the DB connections); DB patcher regex bug fixed (corrupted URLs once, repaired).
- geniex idle-death solved: --keepalive 300 (5 min) was killing the NPU server;
  serve_npu.bat now sets --keepalive 999999.
- Panel v3: webui at proxy ROOT (zstd decode fix), panel at /panel; all endpoints
  accept GET+POST; start_all.bat opens localhost:8188/panel.

## Session 5b — "lost connection" root cause + panel WebSocket bridge
- Symptom: chats via panel (:8188) froze mid-answer + repeating "Connection lost.
  Reconnecting..." toasts; tasks SEEMED unfinished.
- Root causes (2):
  1) Open WebUI 0.11.3 delivers streamed chat content via socket.io over WebSocket
     (sio.emit 'events' to user:{id} room, ENABLE_WEBSOCKET_SUPPORT=True default,
     transports=websocket-only). The panel proxy (HTTP-only catch-all) could NOT
     forward ws:// upgrades -> zero /ws/ requests ever reached webui (verified in
     logs). Generation completed fine server-side (845 tokens, 24 tok/s) but the
     live stream never reached the browser; DB saves only on completion of save flow.
  2) Earlier attempt (10:20) died with 401: auth had just been re-enabled and the
     browser held a stale pre-auth token. Re-login fixed that one.
- Fix: panel.py now has a WebSocket bridge route @app.websocket('/ws/{path}') that
  pipes frames both ways between browser and webui (cookies forwarded upstream;
  client<->upstream pump tasks; clean close on either side ending). socket.io
  handshake verified via panel; full E2E test: streamed chat POST through panel
  delivered 18 'events' frames (response:completion deltas + chat:completion usage)
  to an authenticated socket.io client connected via the bridge.
- Note: browser auth for the socket is in the socket.io 'auth' payload (token),
  which the webui JS does natively - bridge is transparent.

## Session 5c — GitHub publishing (repo built, awaiting user push)
- Repo staged at /tmp/opencode/Snapdragon-NPU-GPU-LLM_optimization (git init,
  main, commit f067b0c, 23 files, 1636 lines). Identity: zabojad75 /
  redacted@example.com. MIT license + NOTICE.
- All paths generalized: panel.py auto-detects WIN_ROOT (scans /mnt/c/Users
  for llmnpu), env overrides LLMNPU_ROOT/LLMNPU_WIN_ROOT/LLMNPU_VENV; bats use
  %USERPROFILE%; sh use $HOME. Validated live: detected fabie's paths, 6 models,
  geniex + quantizer found.
- Includes ALL session fixes: WS bridge (panel.py), gateway-only openwebui.sh
  with safe DB patcher, serve_npu.bat --keepalive 999999.
- New: install_geniex.bat (pinned GenieX v0.6.1 official installer URL),
  setup_wsl.sh (venv + open-webui + websockets/bcrypt), start_all.bat
  generalized, docs (README/SETUP/ARCHITECTURE/BENCHMARKS/QUICKREF).
- Excluded: models, geniex binaries, llama.cpp, webui.db (user data), logs,
  SSH/tunnel experiments, benchmarks raw jsonl.
- NOT pushed: user reviews first; push instructions delivered (create empty
  repo on GitHub as zabojad75, then git remote add + push).

## Session 5d — windowless servers (no console windows)
- Symptom: geniex + llama-server console windows ("minimized") sitting in the
  Windows taskbar all day.
- Fix: hidden.vbs (WScript.Shell.Run ..., 0). serve_gpu.bat / serve_npu.bat
  relaunch themselves hidden on first pass (HIDDEN=1 marks the second pass
  that runs the server); panel.py start_gpu spawns its one-shot launcher
  through hidden.vbs instead of cmd start /min; start_all.bat drops the
  start /min wrappers. Verified E2E: GPU (30b) + NPU restarted via panel API,
  both healthy (fresh server-start lines in logs).
- Bug hit: first VBS draft quoted the whole command as one executable
  ("cmd /c C:\..." as a single program name) — servers never started.
  Fixed by passing program+args separately and quoting each in the VBS.
- Repo: commit 3dee9cf on top of 3783d3f; llmnpu-repo Windows copy re-synced.

## Session 5e — model delete button + NPU/ names + 30B re-download
- Panel top bar now has a garbage-bin button: deletes the selected .gguf from
  disk (confirm dialog with size). Backend /api/models/delete validates
  filename, blocks path traversal, and refuses the loaded model.
- MISTAKE + FIX: first guard compared alias==filename exactly; the served
  alias (qwen3-coder-30b) differs from the stem (qwen3-coder-30b-Q4_0), so the
  loaded 17GB 30B got deleted during testing. GPU server still serves it from
  its mapping (health 200), but file is gone -> re-downloading uncapped via
  finish_30b.sh (fast connection). Guard fixed to fuzzy-match both directions
  + refuse-all when server is up but loaded model unknown; verified (409 keeps
  file, legit deletes return 200).
- Qwen2.5 mystery solved: qwen2.5-coder-1.5b-Q4_0-Q8_0.gguf (5.7M) was a failed
  quantize leftover from the llama-quantize test (it refuses re-quantizing
  quantized files, wrote a stub header then failed). Deleted via the new API.
  Real file: qwen2.5-coder-1.5b-Q4_0.gguf (895M, correct for 1.5B Q4_0).
- NPU rename qualcomm/* -> NPU/*: served IDs come from geniex.json "Name"
  fields (NOT the folder). Renamed models/qualcomm -> models/NPU + patched the
  3 geniex.json Names (backups in ~/llmnpu/geniex-name-backup/). Server serves
  NPU/Gemma-4-E4B-it, NPU/Qwen3-0.6B, NPU/Qwen3-8B :W4A16; inference verified
  on renamed model. VL folder is an incomplete pull (no geniex.json) — left.
  opencode config + repo example + BENCHMARKS updated. Pulls still use
  qualcomm/ HF org (source unchanged).
- Repo: commit 619def0; llmnpu-repo Windows copy re-synced.

## Session 5f — NPU/Qwen3-8B "no answer" diagnosis
- User's PDF question on NPU/Qwen3-8B failed twice (15:01, 15:02) with
  "Provider returned error (streaming): SDKError(Input prompt too long)".
- Root cause: Qwen3-8B is a REASONING model (<think> blocks of 2000+ tokens).
  Prompt (~73 tok) is tiny, but prompt + think overflows geniex's hard 4096
  ctx mid-generation -> server aborts the stream. Also Open WebUI caps output
  at 2048 tokens which the think block alone exceeds (finish=length, no answer
  shown). enable_thinking:false is ignored by geniex.
- Model itself is healthy (direct inference verified 3x). Fix for user: use
  NPU/Gemma-4-E4B-it:W4A16 for NPU chat (instruct, no think; verified '4').
  Qwen3 NPU models effectively unusable for chat via Open WebUI.

## Session 5g — NPU death + restart-button trap
- User's Gemma-4 chat killed the NPU server (~15:12, log ends clean = process
  death, likely OOM loading 9.2GB Gemma on 7.9GB-free RAM, or the recurring
  unexplained Windows-process death). No crash trace.
- "Restart didn't work": the toolbar button is a state TOGGLE. After a death
  the panel can still show NPU up (poll lag), so the click sent /api/npu/stop
  to an already-dead server -> nothing restarted. Fixed with dedicated
  /api/npu/restart (kill, wait 4s, launch unconditionally); button calls it
  when NPU shows down. Verified E2E: killed dead, restart -> all 3 NPU/*
  models back.
- Side finding: Windows processes spawned from TRANSIENT WSL sessions die
  (wscript marker-file test failed from tool shell), while launches from the
  persistent panel process survive. Panel/API remains the reliable path;
  start_all.bat (Windows-side) the other.
- Repo: commit + llmnpu-repo re-synced.

## Session 5h — GPU+NPU coexistence (both running is fine, with one rule)
- 47.6GB machine. Idle NPU server costs ~0.03GB; what matters is LOADED
  models (geniex loads on demand): 30B GPU ~19.4GB, Gemma-4 ~9.3GB,
  Qwen3-8B ~5.2GB, 0.6B ~0.7GB. 30B+Gemma together ~= 41GB used -> ~6GB
  free -> likely what killed geniex at 15:12. Rule: keep both servers up,
  avoid co-loading the two biggest weights; stop GPU (frees 19GB) before
  big NPU chats. Noted in repo QUICKREF.
- CRITICAL until 30B re-download finishes: do NOT restart/switch the GPU
  model — disk file is partial (6/17GB), running server holds the complete
  deleted mapping and serves fine, but a fresh load would fail.

## Session 5i — Gemma-4 "still failed": builtin tool injection filled 4K ctx
- User killed GPU, restarted geniex, retried Gemma-4 -> still "Input prompt
  too long" x3. Direct curl (even 3500-tok prompts) always worked.
- Root cause: Open WebUI injects ~3-4K tokens of BUILTIN tool definitions
  (time, ask_user, web_search, code, knowledge, tasks, calendar... 16
  categories) into every BROWSER chat (gated on session_id present).
  Minimal API repros skipped it -> fit -> worked. Browser -> overflow.
  Proved by session_id repro failing 400, then passing after the fix.
- Fix: per-model meta.builtinTools all-false rows in webui.db `model` table
  for the 3 NPU/* models (user_id=admin required, else pydantic validation
  breaks the model list with 0 user-FIX visible symptom except a skipped
  model; needs webui restart to take effect; no picker duplicates).
  Verified: session_id repro now 200 + real answer; all 3 NPU models answer
  browser-like requests.
- GPU models unaffected (16K absorbs the overhead) — tools stay ON there.
- Documented as required SETUP.md step 7 (Admin UI path + SQL fallback).
- Repo: commit + llmnpu-repo re-synced.

## Session 5j — server lifecycle visibility & control (state machine)
- Background poller (2s) caches health/PID/logs; /api/status reads cache ->
  instant, no per-request timeouts, no false 'down' flicker (was: first-touch
  curl 000 then 200).
- Per-server state machine: off/starting/ready/busy/stopping/crashed + intent
  tracking. Crash detection: process vanished while serving -> 'crashed' +
  one-click restart (fixed ordering so a fresh start/restart intent shows
  'starting', not 'crashed').
- GPU: live tok/s from log; NPU: on-demand/loaded indicator. RAM headroom
  polled every 30s (PowerShell) shown in toolbar.
- New: /api/gpu/restart, /api/logs/{gpu|npu}; partial-file guard refuses to
  load incomplete .gguf (EXPECTED sizes); dropdown shows download % for
  partials (30B shows ▮64%).
- Frontend: two independent lanes (GPU/NPU) each with Start/Stop/Restart;
  state chips with age; buttons follow the machine; transition toasts;
  Servers sheet (live log tails + context-budget checker chars/4 vs 4K/16K).
- Verified live: off->starting->ready (20b), kill->crashed, NPU restart->busy,
  partial guard 409, logs endpoint, RAM 26-31GB.
- Repo: commit d080819; C: copy re-synced.

## Session 5k — fix false "NPU crashed" on busy server
- User: ran a prompt, it worked, but panel toasted "NPU crashed" first.
- Root cause: busy geniex queues health checks (log: /v1/models took 6.7s,
  13.0s, 19.3s during inference). 2s health timeout read "down" while alive.
  /proc PID scan invisible for windowless(wscript)-launched processes, so the
  pid fallback never fired. One failed sample + prev=busy -> instant "crashed".
- Fix (panel.py): two-signal debounced crash detection.
  - crashed only after 3 consecutive health fails AND stale log (>10s) AND
    no live process
  - log-freshness override: growing log = alive -> "busy · health slow"
  - process liveness via tasklist (~0.12s) instead of /proc; health check
    only runs when process alive (dead port eats full timeout otherwise)
  - clear start intent once up, so later death = crash (not masked)
  - removed dead gpu_pid()/proc scan; health timeout 2s->3s
- Verified live: long NPU gen stays "busy · health slow" (was false crashed);
  real kill -> busy -> health slow -> unreachable -> crashed (~24s).
- Repo: commit 718e04e; C: copy re-synced.

## Session 5l — busy/ready semantics + stop/restart race + false "crashed"
- User: NPU "busy" when idle; stopping NPU -> GPU showed CRASHED; NPU
  restarted itself after Stop.
- Root causes (3 real bugs):
  1) busy = log_mtime<3s, but geniex logs the panel's own health-check GETs
     every 2s -> idle always "busy". Fixed: _npu_busy() = chat completion or
     >1.5s queued request in window (real work only). GPU unchanged (llama
     log only grows during inference).
  2) crash fired after 3 failed samples even if server never up (GPU was off
     all session -> "CRASHED"). Fixed: saw_up flag per lane, cleared on every
     user action, set on healthy sample. Cleanly-stopped/never-up -> "off".
  3) npu_restart worker slept 4s then launched unconditionally; a Stop in the
     window lost (self-restart). Also stop intent was cleared when a poll
     caught server still "up" during taskkill. Fixed: ACTION_EPOCH counter,
     restart/start workers abort if superseded; poller keeps stop intent
     alive ("stopping") until process actually dies, then "off".
- Verified live: idle NPU=ready | stop-during-restart -> off (geniex stays
  dead) | genuine kill -> busy-health-slow -> unreachable -> crashed ~20s |
  busy false-positive gone. NPU chip shows "generating" when busy.
- Repo: commit 6bd5256; C: copy re-synced.

## Session 5m — hot-switch models + RAM-aware ctx color coding
- User Q: "Do I need to stop the GPU to load another model?" -> No. Start was
  wrongly disabled while running; now it becomes "⇄ Switch" (backend always
  supported hot-swap: kill+reload). Verified: 30B->8B (~15s), 8B->30B (~20s).
- RAM estimator: GGUF header parser (v3 arrays are u32 elem_type THEN u64
  count — got it right via hexdump after two wrong attempts) -> KV bytes/token
  = layers x key_len x kv_heads x 4 (fp16 K+V). need = weights + KV(ctx) + 2.5
  GB overhead. 30B: 98,304 B/tok -> 21.5 GB @16K (observed ~19.4 GB WS ✓).
- /api/ctx/estimate + LAST_GPU (adopts running model ctx from log banner,
  alias->filename); status exposes gpu_ram.
- UI: ctx select + hint colored green (fits, >=6 GB swap-aware margin) /
  orange (tight <6) / red (won't fit <1.5); swap-aware = switching frees the
  old model's RAM first.
- Repo: commit 70c5394; C: copy re-synced.

## Session 5n — GPU hot-switch port race (server died after switching model)
- User: switched gpt-oss<->qwen3-coder; GPU came up DEAD after the switch;
  OpenWebUI still showed the old model (stale list, server was down so model
  polling errored).
- Root cause: start_gpu killed old server fire-and-forget (kill_gpu thread) +
  blind 2s sleep that ran CONCURRENTLY with taskkill -> new llama-server
  launched while old 30B still held :8081 -> bind failure -> silent death.
  Manual restart worked only because server was already down (gpu_up False).
- Fix: _down_wait(comm) = synchronous taskkill + poll proc_alive until gone
  + 0.5s settle. start_gpu waits when gpu_up OR process lingers; npu_restart
  uses it too (was blind 4s sleep).
- Verified live: gpt-oss->30b (~25s) and 30b->gpt-oss (~15s) both healthy,
  no bind errors.
- Note: gpt-oss-20b is a reasoning model - with tiny max_tokens all tokens
  go to reasoning_content leaving content empty; webui's normal budget is fine.
- Repo: commit c65827a; C: copy re-synced.

## Session 5o — chat 502 + GPU dead after Adreno driver update (32.0.149.0 -> 32.0.172.1)
- User: Chat tab showed {"detail":"Open WebUI not reachable on :3000"};
  GPU service would not start, GPU logs empty (0-byte llama_server.log).
- Chat 502: open-webui process was dead (last alive Sep 9); panel on :8188
  proxies Chat to :3000. Started via scripts/openwebui.sh.
- Shortcut never started Open WebUI: openwebui.sh backgrounds with
  setsid/nohup then exits immediately, and the one-shot `wsl -e` session
  kills the child before it detaches (verified: process gone after wsl -e
  exit). Fix: `sleep 3` after the background launch (start_panel.sh already
  had `sleep 2`, which is why the panel survived). Verified via wsl.exe -e.
- 15:05 shortcut GPU start never spawned: no crash event, no log write until
  the 15:12:55 panel start. serve_gpu.bat passes model+ctx args through
  hidden.vbs (`cmd /c "bat" "30b" "16384"` gets mangled by cmd /c quote
  stripping); arg-less serve_npu.bat worked. Separate bug, still open.
- GPU root cause: new driver's CB.dll (OpenCL userspace, v32.0.172.0) crashes
  at load with 0xC0000409 @ +0x1b1b8 in ANY process (proven pre-existing:
  15:12:10/15:12:55 crash events, faulting path = new DriverStore CB.dll,
  before any manual changes). New CB + new kernel (32.0.172.1) is a matched
  pair, so not version skew. Old CB.dll (32.0.149.0) loads fine.
- Native Qualcomm OpenCL platform is undiscoverable post-update:
  OpenCL_adreno.dll exports only Qualcomm-private qCLDrvAPI_* names (export
  dump), never the standard clIcdGetPlatformIDsKHR, so Khronos-registry
  registration is useless. Old stack loads but yields no platform against
  the new kernel. Only remaining platform is Microsoft OpenCLOn12 (D3D12
  mapping), whose Adreno device lacks cl_khr_fp16 -> stock ggml correctly
  rejects it -> CPU fallback.
- Dead end documented: patched ggml-opencl.cpp to force-accept the OpenCLOn12
  device (FP16/subgroup bypasses) -> crash in OpenCLOn12.dll 0xC0000005 @
  +0x318c4 during model load. Patch REVERTED (git checkout), rebuilt
  BUILD_OK. Do not re-apply without a discriminating test.
- Stabilized state (later superseded by 5p): stock binaries rebuilt; bin kept
  a 9-file OLD-driver shadow set (since removed — bin is pristine now); System32 adreno copy + Khronos Vendors
  entry + wrong-key Enum OpenCLDriverName + PATH entry + all helper
  scripts/tools/logs/dumps removed. GPU serves on CPU (~18 tok/s qwen3-8b),
  NPU restarted, panel shows both ready with real logs, webui chat works.
- Kept driver 32.0.172.1 per user (fixes older GPU crashes). Native GPU
  accel blocked on Qualcomm fixing CB.dll (and/or OpenCLOn12 mapping).

## Session 5p — Vulkan detour: native Adreno enumerates but is slower than CPU
- User: CPU fallback too slow, pursue GPU. Tried llama.cpp Vulkan backend to
  sidestep broken OpenCL (installed VulkanSDK 1.4.357.0 ARM64 via winget).
- Good news: native Vulkan ICD is healthy — vulkaninfo shows Adreno X2-90
  (proprietary driver 0.888.0, api 1.4.351) + Dozen translation devices.
  Fixed two build issues: GGML_VULKAN_SHADERS_GEN_TOOLCHAIN custom file
  (llama's host-compiler detect mixes MSVC cl + clang++, rejected by
  CMake 4.4) + stale ExternalProject cache. Built with GGML_VULKAN=ON,
  GGML_OPENCL=OFF. BUILD_OK.
- Key debug: new qcvk ICD failed to load (error 127) because my old-shadow
  DLLs in bin poisoned its static imports (adreno_utils/libgsluser resolved
  to old versions lacking new exports). Fix: bin keeps only NEW
  adreno_utils.dll + libgsluser.dll (qcvk's exact import closure, no CB.dll
  involved). qcvkarm64xum.dll then loads; `llama-server --list-devices`
  shows one device: native Adreno (28 GB).
- Bad news: native Vulkan gives ~6 tok/s (vs ~18 CPU, vs 261 OpenCL prefill
  on old driver). Verbose log: "No suitable matrix core mode found.
  Disabling matrix cores." Driver exposes VK_KHR_cooperative_matrix but no
  FP16xFP16->FP32 subgroup shapes, so ggml runs scalar shaders. Dead end
  until Qualcomm ships usable coopmat shapes; GGML_VK_VISIBLE_DEVICES and
  memory-tuning knobs tested, no help. Dozen device even worse (~0.5 tok/s).
- Reverted to CPU-only build (Vulkan OFF, OpenCL OFF), bin fully pristine
  (only llama outputs). Bench-verified CPU healthy: pp128 36, tg32 12
  (Sep-3 baseline was pp1024 20 / tg256 5; chat-API micro-timings are noisy,
  trust llama-bench). VulkanSDK left installed for future use.
- Bottom line: with driver 32.0.172.1 there is NO fast GPU path right now
  (OpenCL crashes, Vulkan has no matrix cores). Only proven-fast option is
  rolling back to 32.0.149.0 (Sep-3 benchmarks) — pending user decision.

## Session 5q — GenieX v0.6.1 installed; GGUF-on-NPU tested (hybrid wins)
- Installed official GenieX v0.6.1 CLI (hash-verified) to
  %LOCALAPPDATA%\GenieX CLI (side-by-side; bundled copy backed up, untouched).
  `geniex serve` verified working on alt port with existing NPU models.
- Big finding: `geniex infer` on GGUF ALSO crashes at startup (0xC0000409,
  even --compute cpu) — GenieX's bundled ggml-opencl.dll triggers the same
  CB.dll load crash during backend registration. Workaround proven: prepend
  a dir with 10 OLD-driver DLLs to PATH (kept at llmnpu/geniex-oldshadow/,
  124 MB) so the loader resolves the non-crashing old CB.dll.
- qwen3-8b-Q5_0 GGUF pulled to CLI cache; benchmarked (542-token prompt):
  hybrid prefill 80.5 tok/s (NPU+CPU per-tensor), pinned-npu 46.1, cpu 45.0;
  decode ~7-10 all around (noisy on small samples). Hybrid ≈ 2x CPU prefill.
  Matches upstream docs (hybrid > pinned). Q5_0 works, contrary to Q4_0-only
  hopes — NPU contributes meaningfully on prefill.
- Comparison vs former results: old GPU prefill 261 (3x hybrid), old GPU
  decode ~18 (2x hybrid); llama CPU prefill ~40, decode ~9-12. So hybrid-NPU
  sits between CPU and old-GPU: +2x prefill over CPU, still -3x vs old GPU.
- Panel integration (serve GGUF via second instance / model switch) NOT done
  — next step if user wants NPU-GGUF chat in Open WebUI.

## Session 5r — rollback to 32.0.149.0 done, OpenCL GPU back (2026-09-14)
- User rolled back Adreno 32.0.172.1 -> 32.0.149.0 (driver date 06/02/2026)
  per ADRENO-ROLLBACK-PLAN.md §4, and reset the app to the initial GPU setup.
- Real root cause of the "still no GPU" after rollback: the Sep-10
  `pkg-opencl` rebuild was CPU-only (`GGML_OPENCL=OFF` in a stale
  `build-opencl/CMakeCache.txt`; `arm64-windows-snapdragon-release` preset
  does not set it, and reconfigure without `--fresh` keeps the cached OFF).
  Bin had only `ggml-base.dll` + `ggml-cpu.dll`, log said "no usable GPU found".
- Fix: `scripts\build_opencl.bat` now passes `-D GGML_OPENCL=ON
  -D GGML_OPENCL_USE_ADRENO_KERNELS=ON` with `--fresh`. Rebuilt BUILD_OK;
  `ggml-opencl.dll` present, `GGML_OPENCL=ON` in cache.
- Verified (acceptance per rollback plan §4.6): `llama-bench -m
  qwen3-8b-Q5_0.gguf -p 512 -n 128 -r 3 -ngl 99` -> backend **OpenCL**,
  native `Adreno X2-90` platform, **pp512 273.4, tg128 18.2** (baseline
  ~261/~18 — PASS). Chat smoke via panel-started server (gpt-oss-20b,
  ctx 16384, default): 150 tok/s prompt, 39.4 tok/s gen (matches old GPU
  bench 39.3). No `CB.dll` crash events in the last 24h.
- Notes: start GPU via panel API (`/api/gpu/start`), not `serve_gpu.bat`
  from a transient WSL shell (child dies with the session — Session 5g
  finding, re-confirmed). WSL->Windows must use the gateway IP, never
  localhost (NAT mode). `geniex infer local/qwen3-8b-q50` on the GGUF runs
  clean with no `geniex-oldshadow` on PATH (correct answer "391", no
  CB.dll crash — blocker case from rollback plan §4.6.6 cleared);
  `C:\Users\fabie\llmnpu\geniex-oldshadow` (124 MB) DELETED.
- Current state: GPU `ready` (gpt-oss-20b), NPU `ready`, WebUI up,
  opencode `llamacpp`/`npu` baseURLs on gateway IP. Driver stays on
  32.0.149.0 until Qualcomm ships a fixed release (decline Software
   Center Adreno prompts).

## Session 5r addendum — benchmark validation vs saved baselines (2026-09-14)
- Stopped GPU server, re-ran the exact Sep-3 `bench_compare` set + 20b probe
  (same commit 42f0225, same driver 32.0.149.0), saved to
  `logs/bench_rollback_verify.log`, then restarted GPU (gpt-oss-20b, ready).
- qwen3-8b GPU: pp1024 **261.1** (was 261.2), tg64 **18.5** (was 17.9),
  tg256 **18.5** (was 17.9) — baseline reproduced within ±4%.
- gpt-oss-20b GPU: pp128 **400.1** (was 403.0), tg64 **39.9** (was 39.3).
- qwen3-8b CPU: pp1024 43.2 (was 20.3), tg256 3.9 (was 5.2) — noisy across
  runs (power/thermal/background), not a GPU signal; GPU lanes are the
  acceptance criterion and they pass.
- Git version check: `~/Snapdragon-NPU-GPU-LLM_optimization` HEAD c65827a
  (Session 5n), tree clean. Gap: repo `scripts/windows/build_opencl.bat`
  still has the pre-fix cmake line (no `GGML_OPENCL=ON`, no `--fresh`) —
  the fix lives only in the live `C:\...\scripts\build_opencl.bat`.
  Same for the SETUP.md `--fresh` note. Port to repo before next push.

## Deferred (2026-09-10) — GenieX wiring / driver watch (still open)
- Decision: implement GenieX NPU-GGUF panel wiring LATER (second `geniex
  serve` instance for GGUF models + Open WebUI model entry; needs the
  old-shadow PATH workaround from 5q until the driver is fixed).
- Meanwhile waiting on a new Adreno driver release: expected to fix the
  CB.dll load crash (0xC0000409) and hopefully the missing Vulkan FP16
  coopmat shapes. Re-test GPU (llama OpenCL) + Vulkan as soon as it lands;
  rollback to 32.0.149.0 remains the fallback if the new driver disappoints.

---

## Session 6a — big-context map-reduce pipeline (2026-09-15) — DONE
- User need: yesterday's opencode task had a huge context (57K-tok prompt
  prefill at 38 t/s = ~25 min before first token; >16K doesn't fit the GPU
  lane at all). Built `scripts/context_pipeline.py`: chunk -> map -> reduce
  across lanes.
- Design: fence-aware chunker (```/~~~ safe, paragraph packing, oversize
  line-split, chars/4 token estimate) -> routing (chunks <= NPU budget
  (4096-350) -> NPU Qwen3-8B; oversize re-split to lane budget; GPU packs
  small chunks per call) -> hierarchical reduce on the 30B until notes fit
  16K -> final answer. RAM-safe NPU auto-pick (skips Gemma-4 when 30B loaded,
  per QUICKREF gotcha). Gateway-IP derivation like qwen_gen.py.
- Fixed during E2E: summary ordering (plan position, not sorted-keys),
  Qwen3-8B reasoning leakage (strip `</think>`-style inline reasoning,
  "no preamble, max 250 words" map prompt: map phase 334s -> 178s for a
  17.4K-token corpus), hierarchical_reduce as_completed order scramble.
- Measured on this machine (30B GPU 16K + NPU 8B both up):
  - 17.4K tokens (7 files, 10 chunks): map NPU 178s (17.6 t/s decode,
    21.5K prompt toks), reduce GPU 1 call 44s; total 211s. This input does
    NOT fit the 16K window single-shot - the pipeline's raison d'etre.
  - 113K tokens (6 files, 41 chunks + 3 re-split): map 1155s NPU
    (129K prompt toks, 14.6K completion), reduce 4 GPU calls; total 1284s,
    answer accurate (ports/models/ctx limits/WebSocket bridge all correct).
  - ANSWER QUALITY: 8B map model confabulates some specifics on unfamiliar
    chunks (e.g. mislabels /api/* as WebSocket paths); final 30B reduce is
    faithful to the notes, so errors pass through. For high-stakes extraction
    use `--map-lanes gpu` (slower, better).
- CONTENTION FINDING (important): concurrent GPU+NPU *decode* collapses both
  to ~2 t/s (vs 17-25 solo) - shared DRAM/power. NPU-prefill + GPU-decode is
  fine. The scheduler is therefore PHASED: NPU map queue drains first, then
  GPU map calls. Don't "optimize" this back to concurrent.
- Resume: per-chunk summaries checkpointed to `<out>.ckpt.jsonl` (append
  JSONL, fsync per line, torn-line tolerant, key = sha256(question+chunk)).
  Crash rerun reuses finished chunks: 113K rerun = 18s (vs 21 min).

## Session 6b — 0x18b SECURE_KERNEL bugcheck forensics (2026-09-15)
- The 113K test run at ~16:41 triggered a host BSOD: bugcheck 0x0000018b
  (0x1a, 0x56534d...). Arg2 0x56534d = ASCII "VSM" -> secure-kernel /
  VBS-hypervisor fatal error. VBS is fully ON (status 2, HVCI+CredGuard).
  Minidump: C:\Windows\Minidump\091526-16328-01.dmp.
- NOT new / NOT caused by the pipeline: 4 identical bugchecks (Sep 2, 8, 9,
  15 - same code+args), and WHEA-Logger floods (Event 17, "corrected
  hardware error, PCI Express Root Port") during NPU-heavy sessions: 964 on
  Sep-14 18h (GenieX benchmarking), 190+ at today's boot. Zero WHEA during
  the actual test windows - the faults accumulate at/after boot and around
  sustained NPU load, not during a specific request.
- Web research: 0x18B was a known mass regression on 24H2 x86 in Mar-Apr
  2025 (KB5053598/3656/55523, KIR + KB5058919 fixed it). This is ARM64 in
  Sep 2026 with BIOS UX3607OA.312 (2026-12-07) - same bugcheck class,
  different instance; on Snapdragon it points at the Qualcomm
  hypervisor/secure world under sustained NPU+GPU load. No userland fix;
  latest cumulative KB5125104/4012/6053 installed Sep 9 (after the Sep-8
  crash, so not the cure either).
- Mitigations adopted (both now defaults in the pipeline): `--npu-cooldown`
  (2s default, 3s used for the full test - NPU rests between map calls) and
  checkpoint/resume (a BSOD costs only the in-flight chunk). Full 41-chunk
  test with cooldown 3s: zero WHEA during run, zero crashes. Keep an eye on
  WHEA floods at boot; if 0x18b recurs outside NPU load, report to ASUS/
  Qualcomm with the minidumps (4 saved).
- WSL recovered cleanly on reboot (ext4 recovery, dxg ioctl errors are
  benign boot noise); journald rotated one corrupted file automatically.

## Session 7 — code review, security fixes, server tuning (2026-09-17)
- Repo of record is ~/llmnpu-repo (GitHub zabojad75/Snapdragon-NPU-GPU-LLM_faster);
  work on branch `review-fixes` (4 commits, NOT pushed — push via GitHub Desktop).
  ~/Snapdragon-NPU-GPU-LLM_optimization is a stale copy.
- SECURITY (fixed): panel `alias` went raw into panel_gpu_launcher.bat
  (`alias=x%26calc` = command injection), download `name` allowed `../`
  (overwrite .bat files), all endpoints accepted GET. Now: allowlist
  validation, Host check, state-changing routes POST + `X-LLMNPU: 1` header.
- Firewall: llama-server + geniex had inbound ALLOW rules for ANY remote on
  the Public profile (no auth). `scripts\restrict_lan.ps1` narrows them to
  127.0.0.1 + 172.16.0.0/12 — needs an elevated PowerShell, NOT yet applied.
- Panel: restart keeps ctx; 1 tasklist call/poll + 5 s idle cadence; tail-seek
  logs; downloads to .gguf.part + models/.expected.json; cancel kills Windows
  child; aliases drop quant suffix (qwen3-coder-30b).
- hidden.vbs bug (5o, still open) confirmed + fixed: quoting every arg made
  `cmd /c "bat" "30b" "16384"` never run the bat.
- Pipeline: GPU ctx from /props, GPU concurrency 1, NPU too-long -> GPU phase,
  checkpoint key includes model, retries, /tokenize-calibrated estimate
  (docs+code measured 3.33 chars/token, chars/4 underestimated ~17%).
- Benchmarks (logs/bench_review_2026-09-17.log): -t 4 >= -t 18 on 30B/20B/8B
  (30B pp512 525 vs 502, tg 35.6 vs 34.6); q8_0 KV -21% tg (rejected);
  `--spec-type ngram-mod` 30B code edit 25.3 -> 86.9 t/s, new text unchanged;
  Qwen3-0.6B draft model slower (12 t/s) — rejected, GGUF deleted.
  `-t 4 --spec-type ngram-mod` now default in panel + serve_gpu.bat.
- Deployed to ~/llmnpu + C:\...\llmnpu\scripts (hidden.vbs, serve_gpu.bat,
  restrict_lan.ps1); live panel restarted, 30B @ 32K ready, WS bridge OK.
- Not applied (needs WSL restart): `.wslconfig` `memory=10GB` cap.

## OpenWebUI upgrade (2026-11-11)

### 0.13.0 → 0.13.3 (uv venv, no Docker)
- Backup: `~/openwebui-data/backup-0.13.0/` (webui.db via SQLite backup API, uploads/, vector_db/, requirements.txt snapshot)
- Installed: `uv pip install open-webui==0.13.3` in existing `~/openwebui-venv` (Python 3.12.14, ARM64)
- Restart: `bash scripts/openwebui.sh` — running on `http://localhost:3000`, gateway `:8080`, panel `:8188`
- Version confirmed: **0.13.3** via `/api/config`
- Alembic migrations: **8 applied cleanly** (MFA state, group hierarchy, skill snapshots, model config history, Tool/Function history, knowledge index, apps, auth rows)
- Health checks: OpenWebUI `:3000` → 200, Panel `:8188` → 200, Gateway `:8080` → 404 (expected root; proxy routes functional)
- Key fixes included: `crypto.randomUUID` over HTTP (0.13.2), DeepSeek reasoning with llama.cpp (0.13.3)
- **Re-login expected** due to `auth_session` migration invalidating old sessions
- Rollback path: `uv pip install open-webui==0.13.0` + restore DB from `backup-0.13.0/`

### 0.13.3 → 0.13.4 (2026-11-19)
- Backup: `~/openwebui-data/backup-0.13.3/` (webui.db via SQLite API, uploads/, vector_db/, requirements.txt)
- `uv pip install open-webui==0.13.4` — also pulled `av==14.0.1` (downgrade from 19.0.2), nvidia-cusparselt variant
- Restart: `bash scripts/openwebui.sh`; ready in 5 s
- Version confirmed **0.13.4** (`/api/config`, dist-info)
- No new migrations: alembic still at head `9f6c2a8d1b43`; DB integrity ok, 82 chats / 1 user preserved
- Config preserved: `openai.api_base_urls = 127.0.0.1:8080/v1`, `ollama.enable = false`
- Health: `:3000` 200, panel `:8188` 200, gateway `:8080` 404 root; 0 errors since restart
- Gateway model list now includes `tev1-4b`, 3 NPU models, LiquidAI d1, local d1/qwen3/tev1
- Note: 0.13.4 removes Direct Connections/Tools (moved to Tether); admin-level OpenAI gateway config unaffected
- Rollback: `uv pip install open-webui==0.13.3` + restore DB from `backup-0.13.3/`

### 0.13.5 → 0.14.0 (2026-12-11)
- Note: 0.13.5 was installed 2026-12-01 (backup at `backup-0.13.4/`, incl. `webui.db.raw-copy`)
  but never logged here; this entry covers 0.13.5 → 0.14.0
- Backup: `~/openwebui-data/backup-0.13.5/` (webui.db via SQLite API — integrity ok, 122 chats,
  alembic `5e7a2c9d4b13`; uploads/ 6.1M, vector_db/ 6.2M, requirements.txt)
- `uv pip install open-webui==0.14.0` — dep changes: fastapi 0.136.3→0.163.2,
  +icalendar 7.3.0, +pydantic-monty trio 1.6.0, +tzdata, nvidia-cusparselt variant;
  (0.13.5 already had alembic 1.18.4 / chromadb 1.5.9 / httpx2 2.16.0)
- Restart: `bash scripts/openwebui.sh`; ready in 10 s; v0.14.0 banner in log
- **9 new migrations applied**: `5e7a2c9d4b13 → 3b7e1c9a5f20` (memory folder_id,
  automation triggers/actions + expires_at, notification events rename, team tables,
  chat tasks→todos rename, tasks, calendar_event alert_at, **hash api keys**)
- DB integrity ok after migration; 122 chats / 1 user preserved
- Config preserved: `openai.api_base_urls = 127.0.0.1:8080/v1`, `ollama.enable = false`
- Health: `:3000` 200, panel `:8188` 200 (WS 101), gateway `:8080` 404 root;
  0 errors since restart; only pre-existing warnings (CORS `*`, pydub/ffmpeg,
  Ollama ports unreachable — informational, provider disabled)
- Gateway `/health` ok (backends 8082 + 18181 up); model list changed gateway-side:
  `Qwen4-35B-A3B-UD` replaces `tev1-4b`, `NPU/Hy-MT2-1.8B:Q4_0` added (9 models)
- End-to-end: completion via `Qwen4-35B-A3B-UD` → "OK", finish `stop`, usage 25 tok
  (tev1-0.8b got expected 503 `gateway_refused` — GPU busy with Qwen4, not loaded)
- Release highlights: security fixes (strongly recommended update), Teams/sharing,
  programmable automations, CalDAV two-way calendar sync, paragraph-level citations,
  programmatic tool calling, big performance pass (streaming, sidebar, uploads)
- Rollback: `uv pip install open-webui==0.13.5` + restore DB from `backup-0.13.5/`
  (migrations are one-way; api keys are hashed by the final migration)

### Post-upgrade cleanup (2026-11-11)
- Validation found `ollama.enable=true` pointing at dead `localhost:11434`
  (Ollama uninstalled) → repeated connection errors on every model list.
- Pre-change backup: `~/openwebui-data/backup-config-2026-11-11/webui.db`
- Set `ollama.enable=false`, restarted via `scripts/openwebui.sh`
- Verified: 0.13.3 still healthy (:3000 200, panel :8188 200, gateway :8080 404 root),
  zero `:11434` errors after restart, session/chats intact

---

## Session 8 — job history, real metrics, abort status, NPU calibration, spec re-check (2026-11-16)

### Findings that motivated it
- `jobs.json` kept only the last 100 jobs (`JOBS_KEEP = 100` in
  `~/mail-assistant/gateway.py`). At mail-run rates (59 judge calls in 4 min
  this morning) the retained 100 spanned **67 minutes** — the "3 months of
  jobs" asked for did not exist; only STATUS.md remembered it.
- The ledger stored only heuristic estimates (`~est tok` = chars/2.5), no real
  token counts; `llama_server.log` is overwritten on every restart.
- Both "error" jobs were `Connection reset by peer` client disconnects (one was
  the user killing an 8-min opencode run) — indistinguishable from crashes.

### Implemented (gateway.py, panel.py + build/step*, docs)
- **Append-only archive**: every finished job is one JSON line in
  `run/jobs-YYYY-MM-DD.jsonl` (~200 B/job, no rotation). jobs.json keeps the
  100-entry live tail for the panel. One-shot `_migrate_ledger()` seeded
  today's 100. Panel counters count archives + live in-flight only (no double
  counting), 30 s cache; new `GET /api/jobs/history?start&end&model&limit`
  returns per-model aggregates (jobs/done/error/refused/aborted/busy_s/
  tok_per_s) plus records.
- **Real metrics**: `_forward()` keeps the response tail and `_response_meta()`
  stores OpenAI `usage` + llama.cpp `timings` (`predicted_per_second`) with the
  job; SSE streams fall back to counting `data:` events when the client did not
  ask for stream usage (no injection — clients unchanged).
- **aborted vs error**: client write failures → `aborted` ("client
  disconnected"); backend read failures/timeouts → `error` ("backend died
  mid-stream"/"backend timeout"). Panel has a grey `aborted` chip, excluded
  from the error count.
- **NPU tokenizer calibration**: completed `NPU/*` jobs feed an EWMA of
  chars/token in `run/npu_calib.json` (seeded from the conservative 2.5
  default rather than the first sample, α=0.2, outliers rejected), used for
  the 4096 cap check and in the 413 message. Live-tested with the NPU up:
  geniex reports real `usage`; two 734-char samples → ratio 3.44 and
  `GET /api/jobs/history` shows the NPU job's tokens; a 22k-char prompt was
  refused with "needs ~4480 tokens (5.04 chars/token, calibrated)".
- **Spec A/B on Qwen3.6-35B** (`scripts/spec_ab_35b.py`, results in
  `benchmarks/spec_ab_35b_2026-11-16.jsonl` and docs/BENCHMARKS.md): none
  28.4 t/s, **ngram-mod 32.1 (+13 %)**, n-match 12 → 31.1, short drafts 30.5.
  Defaults kept — acceptance is workload-dependent (0.22 agentic loop vs
  0.48–0.78 code edits), no reason to disable.
- Deferred by user decision: tev1-4b on a dedicated llama-server (:8082/:8083)
  — today's serialized-through-:8081 setup is acceptable; needs per-port gates
  in GpuGate to pay off anyway.

### Verified live
- Non-streaming test job: `usage.prompt_tokens=17 completion_tokens=48`,
  `timings.predicted_per_second=26.4`. Aborted stream → job `aborted · client
  disconnected`. Counters after tests: 107 done / 2 error / 1 refused /
  1 aborted, no stuck jobs, 111 archived lines.
- Panel restarted via `scripts/start_panel.sh`, gateway via `mailctl.sh
  restart`; GPU restored to Qwen_Qwen3.6-35B-A3B @ 32768 (panel API).
- Independent review by the local Qwen3.6 subagent produced one false
  positive (claimed the NPU-fallback path never closes its job; `_forward()`
  closes on every path) — checked and dismissed.
- Not done: repo sync (`~/llmnpu-repo` has unrelated uncommitted edits);
  mail-assistant README updated in place.

---

## Session 9 — NPU decision model for the mail judge (2026-11-16)

### Question
Is there a decision model that runs efficiently on the Hexagon NPU? (The judge
today is tev1-4b on the Adreno GPU: ~3 s per call, and it forces model
hot-switches between mail runs and coding.)

### Research findings
- `tev1` is Together AI's decision-model family (Tev1-4B / Tev1-0.8B), both
  Qwen3.5 fine-tunes — the local `tev1-0.8b-q8_0.gguf` says `Tev1 0.8B` /
  base `Qwen/Qwen3.5-0.8B`.
- GenieX v0.11 (installed here) added **`geniex decide` + `/v1/decisions`**
  with native decision adapters (`lfm3-d1`, `lfm2-d1-omni`, `openjev`, `nimble`).
- Liquid AI publishes decision-only GGUFs; `d1-2B` ships **Q4_0** (the one
  precision that lands on the Hexagon NPU), others need BF16→Q4_0.
- Installed CLI was v0.6.1 → upgraded to **v0.11.0** (`geniex update`). The
  panel's NPU chat server still uses its bundled v0.6.1 engine
  (`llmnpu/geniex/engines/...`), so it is unaffected.
- 2026-12-01: CLI upgraded v0.11.0 → **v0.12.0** (`geniex update`, official
  installer, verified `--version`: QAIRT 2.51, llama.cpp @ 93cf736). Brings
  Gemma 4 thought-opener fix after tool responses + IQ9 NPU ubatch perf.
  Drivers deliberately NOT touched: GPU stays on Adreno 32.0.149.0 (172.x/181.0
  break OpenCL — crash in 172, 7x slower in 181, llama.cpp #31960), NPU driver
  stays 30.0.230.10000. NPU model builds still AI Hub manifest v0.61.0
  (v0.67.0 exists but only numerics bumps, same arch/ctx/QAIRT-min).

### Implemented
- Gateway `/v1/decisions` lane → `LLMNPU_DECISION_PORT` (default 18182), job
  ledger as `NPU-decide` (e.g. `done · 2 question(s) · python · ok`).
- Panel `POST /api/decide/start` (+ `decide_up` in `/api/status`) launches
  `scripts/serve_decide.bat` windowless from the persistent panel process;
  `start_all.bat` starts it as step [4/6]; `start_panel.sh` pokes the endpoint.
- `scripts/serve_decide.bat`: GenieX CLI `serve --host 0.0.0.0:18182
  --keepalive 999999 --compute npu` (model cache as data dir).
- `judge.py`: NPU-first via `/v1/decisions` (one request, three questions);
  escalates to tev1-4b when `needs_reply` confidence < `JUDGE_DECIDE_CONF`
  (0.6) and the 4B is loaded; falls back entirely when the lane is down;
  `judged_by` records the actual model. `--dry-run` / `--ids` for testing.
- `eval_decision_npu.py` + `benchmarks/decision_npu_2026-11-16.jsonl`:
  replays judge prompts on judged mail and reports agreement/latency.
- Q4_0 artifacts: `models/tev1-q4/` (requantized with `--allow-requantize`),
  `models/d1-omni-q4/` (BF16→Q4_0, `_src/` keeps the BF16).

### Measurements (120 emails, identical prompts, X2 Elite NPU)
| model | needs_reply | due | urgency | per email |
|---|---|---|---|---|
| **d1-2B Q4_0** | **91.7 %** | **89.2 %** | 65.8 % | **0.51 s** |
| d1-omni-600M Q4_0 | 52.5 % | 56.7 % | 25.8 % | 0.27 s |
| Tev1-0.8B Q4_0 | 43.3 % | 74.2 % | 29.2 % | 0.46 s |
| tev1-4b (GPU ref) | – | – | – | 6.23 s |

Agreement vs tev1-4b re-run on the same prompts (the stored verdicts are stale:
the 4B reproduces only 67 % of them). d1-2B confidence gate: 75 % agreement
below 0.6, 82 % at 0.6–0.8, **100 % at ≥0.8** — hence the escalation rule.

### Verified live
- Gateway `/v1/decisions` → 1.46 s cold / 0.45 s median, ledger `NPU-decide`.
- 30-email dry run: 75.7 s wall (2.5 s/email), 47 % escalated on that (hard,
  newest) subset; 6-email run with Qwen3.6 loaded (no 4B) kept everything on
  d1-2B as designed. GPU restored to Qwen3.6 @ 32768 afterwards.
- Known limit: d1-2B NPU rejects a single question above ~2.5 k chars
  (`SDKError -100016`), so the judge trims the body to 2000 chars for that lane.

## Session 10 — panel fit-estimate honesty: mmap memory visibility (2026-12-14)

### Diagnosis — why the CPU card said "will not fit" and then loaded anyway
- Qwen4-35B-A3B-UD-Q3_K_XL (30.9 GB file) started on the CPU lane fine, yet the
  panel first showed `✗ needs ~34.8 GB — will not fit` (16.1 GB free) and then
  `▲ may fit` (11.8 GB free). Same 34.8 GB estimate both times — only `avail`
  differed: before start it was plain free RAM; after the GPU lane stopped,
  mutual exclusion credits the other lane's RAM as releasable, so the shortfall
  (10.2 GB) dropped under the ½×weights mayFit threshold (15.4 GB).
- It fit because the estimate assumes full weight residency. llama-server mmaps
  the GGUF (load took 0.16 s — impossible for a real 30.9 GB read), MoE sparsity
  keeps ~3B/35B params hot, and Windows counts standby/file-cache as Available.
  Measured on the live lane: working set 23.0 GB but private memory only
  12.5 GB — the WS/private gap is the mmap'd, evictable weight pages.

### Implemented (panel.py, index.html)
- `_lane_mem_gb(port)`: WorkingSet64/PrivateMemorySize64 of the llama-server
  listening on a lane port (identified by port, not image name — the mail judge
  on :8083 shares the image). Published as `gpu_ws/gpu_priv/cpu_ws/cpu_priv` in
  `/api/status`, refreshed with the 30 s RAM cycle, gated on the lane being up.
- System card line `CPU 24.8/14.1 GB ws/private` with an explanatory tooltip.
- `cpu_ram`/`gpu_ram` hold fallback chain is now observed delta → actual private
  memory → static estimate. Before, a panel restart lost the observed hold and
  the estimate fallback credited a running lane ~20 GB too much (cpu_ram 34.8
  vs real 11.8) — a false-green fit path.
- CPU card ctx hint gets the GPU card's already-loaded branch: same model + ctx
  serving → `✓ loaded — N GB available` instead of a fresh fit estimate (the
  original complaint). Selecting a different ctx restores the honest estimate.
- mayFit / will-not-fit messages now append the actual free RAM
  (`… available N GB`) on the CPU card, matching the GPU card's wording.

### Deliberately NOT changed
- The ½×weights mayFit threshold stays as-is: it is tuned against observed
  false-greens (comment 2026-12-11); recalibrating it from one mmap'd-model
  datapoint risks flipping real shortfalls to green. Transparency (ws/private
  display + available-RAM suffixes) was preferred over re-tuning the heuristic.

### Verified live
- `/api/status`: `cpu_ram: 14.1` (private fallback after restart; was 34.8),
  `cpu_ws: 24.7 / cpu_priv: 14.1`; GPU lane down → `gpu_ws: null, gpu_ram: 0`.
- Panel UI (Playwright): CPU card `✓ loaded — 5 GB available` at 128k, honest
  `▲ needs ~34.1 GB — may fit (mmap-paged, available …)` when switched to 64k,
  back to `✓ loaded` at 128k; System card ws/private line + tooltip render.

## Session 11 — CPU lane pinned-RAM estimate: MoE mmap fraction (2026-12-17)

### Why
- Session 10 left the CPU card's cold-start estimate at full weight residency
  (Qwen4-35B @128k: `✗ needs ~34.8 GB — will not fit`, 17.4 GB free) even
  though the model loads fine — the user hit exactly that false negative again.

### Implemented (panel.py, index.html)
- `_gguf_parse` now detects MoE via `<arch>.expert_count`; exposed as
  `_gguf_is_moe()` and a `moe` field on `/api/ctx/estimate`.
- `_cpu_weights_pinned_gb()`: weights the CPU lane truly pins — full file for
  dense models, `1/3 × file` for MoE (`_CPU_MOE_TOUCHED_FRAC`). Calibration:
  2026-12-14 Qwen4-35B-A3B (256 experts, 8 used), 30.9 GB file @128k pinned
  12.5–14.3 GB private = KV ~1.4 + overhead ~2.5 + ~⅓ of the weights;
  re-confirmed 2026-12-17 (private 11.4 GB).
- `_cpu_ram_need()` (also the cpu_ram hold fallback after a panel restart)
  now returns the pinned figure; `/api/ctx/estimate` adds
  `weights_pinned_gb`.
- CPU card verdict (`cpuCtxChanged`): need = pinned weights + overhead + q8
  KV; tiers are fits ≥ 1.5 GB margin, tight ≥ 0, then the ½×weights
  mmap-paged mayFit branch for shortfalls (dense models keep full-residency
  need, so their behavior is unchanged). MoE fits/tight hints say
  `(mmap-paged MoE, q8 KV)`; per-ctx option classes use the same math.

### Result & verification
- Qwen4-35B @128k with 17.4 GB free: `✓ needs ~14.2 GB (mmap-paged MoE,
  q8 KV) — fits` (was `✗ ~34.8 GB will not fit`); with only 8 GB free it
  still honestly shows `▲ may fit (mmap-paged)`.
- Live: `/api/ctx/estimate` Qwen4 → `weights_pinned_gb: 10.29, moe: true`,
  bielik → pinned = full 11.87, `moe: false`; `/api/status` CPU lane up,
  `cpu_priv: 11.4` (inside the calibrated band, below the 14.2 estimate —
  conservative as intended). Frontend math simulated against the live
  payload for Qwen4 (4k–128k all ok) and bielik; `node --check` + AST OK.
- Frontend verdict branches were arithmetic-simulated, not browser-tested
  (no Playwright in this session) — worth a glance on next panel reload.
