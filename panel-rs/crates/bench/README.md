# llmnpu-bench

OpenAI-compatible benchmark client + decision-matrix reporter — the first Rust
crate of the Python→Rust rewrite (plan M1), used directly on rented GPUs for the
NemoChonk quant/GPU ladder.

## Build

```bash
cd panel-rs && cargo build --release
# binary: panel-rs/target/release/llmnpu-bench
```

## Subcommands

```bash
# speed suite (short ~500-tok prompt + long ~25K-tok prompt), one jsonl row per prompt
llmnpu-bench run --url http://127.0.0.1:8081 \
  --out benchmarks/gpu_run.jsonl --cost-hr 0.44 \
  --tag nemochonk_iq2_xxs_4090_ngl22_c16k \
  --meta quant=UD-IQ2_XXS --meta 'offload=ngl=22;n-cpu-moe=8' --meta ctx=16384

# quant quality battery: 20 fixed prompts, greedy decode (temperature 0, seed 42)
llmnpu-bench run --url http://127.0.0.1:8081 --suite quality --out ref.jsonl --tag ref
llmnpu-bench agreement --reference ref.jsonl --candidate cand.jsonl

# decision matrix (markdown) from any number of jsonl files
llmnpu-bench report benchmarks/*.jsonl --out benchmarks/decision.md
```

Rows contain: `timings` (verbatim llama-server object — same fields the panel
gateway writes to `run/jobs-*.jsonl`), `usage`, `self_timing` (TTFT / self-measured
tok/s fallback), `cost_hr`, `cost_per_m_out_usd`, `output` (quality suite only),
and `meta`: gpu/vram/host_ram/cpu detected via `nvidia-smi` + `/proc`, llama-server
`/props` (model file name, n_ctx, slots), plus all `--meta k=v` pairs.

Cost formula: `cost_per_m_out_usd = cost_hr / (decode_tok_s * 3600) * 1e6`.

Suites: `short` (~500 prompt tokens), `long` (~90 KB prompt), `standard` (both),
`quality` (20 deterministic prompts for the agreement score).

## Phase A recipes (vast.ai instance)

Instance: RTX 4090 24 GB, host RAM ≥ 64 GB, disk ≥ 120 GB, on-demand.

```bash
# 1. llama.cpp tools (llama-server + llama-bench + llama-perplexity)
docker pull ghcr.io/ggml-org/llama.cpp:full-cuda

# 2. model quant (repeat per candidate; two on disk max)
pip install -U hf hf-transfer
hf download unsloth/NemoChonk-Nano-95B-A7B-Preview-GGUF \
  NemoChonk-Nano-95B-A7B-Preview-UD-IQ2_XXS.gguf --local-dir /root/models
# sha256 must equal 72a642e0b534291b6af359d08813d31d674d33cd0c5312ee035c0dc081b55839

# 3. serve — offload ladder example (experts partially on CPU)
docker run --rm -d --gpus all --name llm -v /root/models:/models \
  -p 8081:8081 ghcr.io/ggml-org/llama.cpp:server-cuda \
  -m /models/NemoChonk-Nano-95B-A7B-Preview-UD-IQ2_XXS.gguf \
  -c 65536 --ctk q8_0 --ctv q8_0 -np 1 -ngl 99 -n-cpu-moe 16 --host 0.0.0.0

# 4. bench (binary built locally, scp'd to the instance)
./llmnpu-bench run --url http://127.0.0.1:8081 --suite standard \
  --out q_IQ2_XXS_4090_ngl99_ncpumoe16_c64k.jsonl \
  --cost-hr 0.44 --tag iq2_xxs_4090_ngl99_ncpumoe16_c64k \
  --meta quant=UD-IQ2_XXS --meta 'offload=ngl=99;n-cpu-moe=16' --meta ctx=65536

# 5. micro numbers
docker exec llm llama-bench -m /models/<quant>.gguf -p 512 -n 128 -ngl 99 -ncmoe 16
```

Quant-selection flow (plan A3a):
1. `llama-perplexity` on a shared text sample per quant (reference: UD-Q8_K_XL).
   If the `nemochonk` arch is unsupported there → run `--suite quality` per quant,
   `agreement` vs the Q8_K_XL reference run.
2. quick `llama-bench` + one `--suite short` run per quant (not a full grid).
3. full offload/ctx grid only on the winner (A3b).

## Validated

- 2026-12-28: mock SSE server — full flow (run/quality/agreement/report).
- 2026-12-28: real `llama-server.exe` (Unsloth build b13099) + Hy-MT2-1.8B —
  server `timings` keys identical to `run/jobs-*.jsonl`, self-timing within 2%.
