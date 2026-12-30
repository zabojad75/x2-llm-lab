Tested **bmoe-cli v0.61.0** (pre-release, windows-arm64) on the Adreno X2-90 laptop (Snapdragon X2 Elite Extreme, 48 GB, driver 32.0.187.1, Windows 11 ARM64, quiet machine: CPU lane stopped, NemoChonk-Nano-95B-A7B UD-Q2_K_XL).

**1. `bmoe-cli -m …UD-Q2_K_XL.gguf --plan-only` with no environment variables at all — no crash, exit 0.** Previously GPUOpenCL died in its probe (`signal -1073740791` / `status error -30` at `mul_mat_id.cpp:666`); now:

```
plan: device GPUOpenCL: one token 39 GiB/s (same result), 512 tokens wide 205 GiB/s (same result); this model's layer: experts 35.4, dense 79.4 GiB/s; crossing 32 us, probed in a process of its own
plan: device CPU (host): one token 27 GiB/s (same result), 512 tokens wide 115 GiB/s (same result); this model's layer: experts 25.4, dense 67.5 GiB/s; crossing 0 us
plan: device Vulkan0: UNUSABLE - its probe ended the process that ran it (signal -1073740791)   # no bf16 env set
plan:   prefill-device off        [measured] a streamed prefill writes only the experts a prompt routes to, one expert at a time, which GPUOpenCL's layout of this model's expert tensors does not allow, and no other device here was measured on a prompt; GPUOpenCL was not weighed: its buffer layout pads or re-lays out an expert tensor so the prefill arena cannot write one expert at a time
plan:   devices        cpu only   [measured] ...
```

Both #974 fixes confirmed on this hardware:
- **routing-id stride in the layer probe**: GPUOpenCL probes clean without `GGML_OPENCL_MOE_GEMM_IQ=0` and reports the full wide rate now — **205 GiB/s** wide (≈1.8× the host's 115), vs 143 GiB/s with the old workaround; identical results, in its own process.
- **plan-time arena rejection**: the planner now refuses GPUOpenCL as a prefill device at plan time with the reason ("its buffer layout pads or re-lays out an expert tensor so the prefill arena cannot write one expert at a time") instead of arming then failing at load. `cache-mb 22810`, predicted 84.5 ms/token, `devices cpu only`.

**2. Same `--plan-only` with only `GGML_VK_DISABLE_BF16_NATIVE=1`** (still no OpenCL env): Vulkan0 probes (47 GiB/s one token / 58 wide, experts 34.4 / dense 82.7), GPUOpenCL 40 / **205**, CPU 28 / 112. Plan: `prefill-device off [measured] Vulkan0 computes … 512 tokens wide at 0.5x the host's rate, which is not a win worth a second placement; GPUOpenCL was not weighed: its buffer layout pads or re-lays out an expert tensor so the prefill arena cannot write one expert at a time`; `devices cpu only [derived] 2 device(s) registered and no weight going to any of them`; `device-cache-mb 0` (14.48 tok/s all-Vulkan vs 11.32 streamed on the cores, priced from probed rates).

So with v0.61.0 on X2-90: no probe crash without any env, the bad plan is refused up front, and the planner still picks CPU-only (Vulkan 0.5× host wide; OpenCL correctly not weighed for a streamed prefill until #936 makes single-expert addressing possible). Once #936 lands, GPUOpenCL's probed 1.8× wide rate is the one to retry.
