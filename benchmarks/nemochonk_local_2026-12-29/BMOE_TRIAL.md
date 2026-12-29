# Phase 1 — BigMoeOnEdge v0.60.0 trial (Windows ARM64, Snapdragon X2 Elite Extreme)

Date: 2026-12-29 · Repo: `~/llmnpu` · Plan: `~/.opencode/plan/bigmoe-validation.md`

## Setup

- `bmoe-cli-v0.60.0-windows-arm64.zip` (sha256 `79e1082b…abde`, 15,964,575 B, plain build — not `-npu`)
  → `C:\Users\fabie\BigMoeOnEdge\bmoe-cli-v0.60.0-windows-arm64\`
- Model: `NemoChonk-Nano-95B-A7B-Preview-UD-Q2_K_XL.gguf` (38,325,811,744 B), ctx 262144
- Machine: Snapdragon X2 Elite Extreme, 18 cores, **48 GB** (48,758 MiB), Adreno X2-90,
  GPU driver 32.0.187.1 (Qualcomm OpenCL 3.0 build 903.0), Windows 11 ARM64 10.0.28000.3782
- Two llama.cpp builds on the box: Unsloth prebuilt **b13729** CPU-only (CPU lane :8082, the
  baseline) and the user's own **build 2326 / 0a59041a** OpenCL build (`pkg-opencl`, GPU lane :8081).
- MTP head: `mtp-NemoChonk-Nano-95B-A7B-Preview-UD-Q8_0.gguf` (3.53 GB, sha256 `634a6f41…69ce`)

## 1. Planner verdict — GPU devices fail their probes

`--plan-only` / `--auto --plan-explain` report:

```
plan: device Vulkan0: UNUSABLE - its probe ended the process that ran it (signal -1073740791)
plan: device GPUOpenCL: UNUSABLE - its probe ended the process that ran it (signal -1073740791)
plan: device CPU (host): one token 27 GiB/s (same result), 512 tokens wide 106 GiB/s ...
plan:   devices        cpu only   [measured]
plan:   prefill-device off        [measured] every device here failed its own probe ...
```

So **GPU prefill did NOT arm** — not due to the #936 arena padding or the fp16 correctness gate,
but because the device probe itself dies. Root cause captured with `--probe-device`:

- `--probe-device GPUOpenCL` (Q2_K_XL **and** IQ2_XXS):
  ```
  ggml_opencl: status error -30 at .../ggml-opencl/ops/mul_mat_id.cpp:666
  .../mul_mat_id.cpp:666: GGML_ASSERT(0) failed
  ```
  `-30` = `CL_INVALID_VALUE` in the MoE expert matmul (`mul_mat_id`) on Adreno X2-90 / driver
  32.0.187.1, in bmoe's Dec-25 `ggml-opencl.dll`. In-process (`--no-isolated-probes`) the device is
  selected and the Adreno binary kernel library loads; the crash is at the kernel/op stage.
  Swapping in the **older `adreno-opencl-kernels.dll` (Oct 14)** from the user's working
  `pkg-opencl` build — which runs the same Adreno OpenCL fine — did not change the failure
  → it is bmoe's `ggml-opencl` code path, not the kernels file.
- `--probe-device Vulkan0`:
  ```
  ggml_vulkan: compute pipeline creation failed for mul_mat_vec_bf16_f32_f32:
    vk::Device::createComputePipeline: ErrorUnknown
  FATAL ERROR: Internal assertion error
  ```

Regimes chosen by the planner:
- **Machine free** (37.9 GiB available of 48.8): `regime fits` (36.5 GiB model vs 36.4 GiB usable)
  → `moe-stream off`, resident in RAM; "streaming declined: what is left on the host fits in this
  machine's residency budget; streaming it from flash would only add reads that resident weights
  do not need".
- **CPU lane resident** (25.0 GiB available): `experts-stream`, cache 20.7–26.5 GiB of the 32.7 GiB
  expert set (63%), credited 92 % prior hit rate; predicted 93.0–97.2 ms/token (10.3–10.8 t/s).

## 2. Measured results (Q2_K_XL @262144)

`llmnpu-bench` short suite = 530-token prompt / 400 output tokens unless noted.

| Config | Decode t/s | Prefill t/s | Notes |
|---|---:|---:|---|
| llama-server b13729, no MTP | **15.37** | 23.80 | baseline; long 17K prompt: 13.26 / 43.21 |
| llama-server b13729, **MTP n=3** (kept) | **17.19** | 22.83 | acceptance 0.749 |
| bmoe-server `--auto` (8 threads), streaming | 11.5–11.7 | 21–26 | `q2xl_bmoe060_short*.jsonl` |
| bmoe-server `-t 10 --threads-batch 18`, streaming | 12.41 | 17.35 | matched tuning |
| bmoe-server + MTP n=3 (draft 3, p_min 0.6, t10) | 11.70 | 23.00 | cache shrank 30.8→17.1 GiB for the head |
| bmoe-server, identical prompt resent | 11.74 | — | `cache_n=526` / 530 reused |
| bmoe `--auto` protocol, machine free (resident), run 1 / **run 2** | 14.37 / **14.54** | 12.0 / 11.7 (41-tok prompt) | `read_MiB=0`, regime fits |

### Controlled two-turn follow-up test (`followup_test.py`, 1054→1130 tokens)

| Server | Turn 1 prefill | Turn 1 decode | Turn 2 re-prefilled | Turn 2 prefill | Turn 2 decode |
|---|---:|---:|---:|---:|---:|
| llama-server b13729 + MTP n=3 | 32.4 t/s | **15.90** | 80 of 1130 (cached 1050) | 40.7 t/s | **17.47** |
| bmoe-server v0.60.0 (t10 + MTP n=3) | 44.4 t/s | 14.29 | 76 of 1130 (cached 1054) | 28.0 t/s | 13.56 |

Context reuse is **equal** (both re-prefill ~76–80 tokens; llama-server's own Dec 28 agent
sessions already had 5,216,205 / 5,221,822 prompt tokens cached = 99.9 %).

### Output sanity (greedy quality suite, 20 prompts × up to 160 tokens)

`llmnpu-bench agreement`: **19/20 exact**, one difference (`q10-algo-quicksort`: llama
"…divide-and-conquer algorithm" vs bmoe "…divide-and-conquer", word agreement 0.80). 13/20
outputs are empty on both sides because NemoChonk spends the 160-token budget in reasoning.

## 3. Gate outcomes (plan §Phase 1)

- Decode ≥ ~13 t/s, within ~5 % of current lane: bmoe best 12.4 t/s streaming (14.5 resident)
  vs llama-server lane 15.37 no-MTP / 17.19 MTP n=3 → **FAIL** (19–32 % slower on decode).
- Follow-up reuse ≥ 2× better than llama-server: reuse is equal → **FAIL**.
- Agreement sane: **PASS**.
- **Overall: Phase 2 (panel integration) NOT triggered.** Production lane stays on
  Unsloth llama-server b13729 + MTP n=3 (sidecar kept). No production change from bmoe.

## 4. Upstream report

Benchmark-report issue filed on Helldez/BigMoeOnEdge:
**https://github.com/Helldez/BigMoeOnEdge/issues/972** — hardware, protocol run 2
(`regime fits`, 14.54 t/s, `# summary` + plan lines), and the device-probe crash details
(OpenCL `mul_mat_id` assertion, Vulkan pipeline error) — the first Snapdragon X2 laptop report
they ask for.

## 5. Artifacts

- Bench rows: `q2xl_bmoe060_short*.jsonl` (4), `quality_bmoe060.jsonl`, `quality_llama_b13729.jsonl`,
  `agreement_bmoe_vs_llama.json`
- Planner/CLI output: `bmoe_plan_q2xl.txt`, `bmoe_plan_q2xl_inproc.txt`, `bmoe_auto_q2xl.txt`,
  `bmoe060_proto_run1.txt` / `bmoe060_proto_run2.txt` (+ CSVs)
- Follow-up: `followup_test.py`, `bmoe060_followup.txt`, `llama_b13729_followup.txt`
- Server logs: `bmoe060_server*.log`
- Note: a dead `bmoe-server` process (PID 10052 at 0 WS/0 threads, access denied to kill) lingered
  after the MTP run; it holds no memory and does not affect the lanes. Temporary Windows `.bat`
  bench helpers were removed.
