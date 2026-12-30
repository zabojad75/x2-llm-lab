# EP. 01 — YouTube metadata pack

## Title options (pick one, A/B test the top two)

1. **We made a laptop AI twice as fast — without a GPU** *(recommended)*
2. **2.5 hours → 1h 18m: local AI on Snapdragon X2 Elite**
3. **The NPU is the secret: making a 35B model twice as fast on a laptop**
4. **I ran a 35B AI on a Snapdragon laptop — then cut the time in half**
5. **No NVIDIA, no cloud: faster local AI on the Snapdragon X2 Elite**

Rule of thumb: keep the win in the first 45 characters for mobile.

## Description (paste as-is)

```
We cut a 2.5-hour local coding task down to 79 minutes on a Snapdragon X2 Elite Extreme laptop — no NVIDIA, no cloud, same validated quality.

In this episode: the 35B model and the task, the GPU-cache software that couldn't run on ARM, a fine-tune that thinks less (ThinkingCap), a GPU detour into BigMoeOnEdge (two bugs fixed, one blocker left), and the surprise winner: a tiny 1.2B model running on the idle Hexagon NPU as a per-turn "coach".

Chapters (timed to the michael TTS draft; adjust ±2 s for the final cut)
0:00 The 2.5-hour task
0:29 The setup: X2 Elite Extreme + Qwen4-35B
1:31 Why the obvious answer didn't work
1:52 Win #1: make it think less (ThinkingCap)
3:05 The GPU detour: BigMoeOnEdge
4:47 The surprise: use the NPU as a coach
5:53 Testing it honestly (ablation, stacking, variance, a trap)
7:27 The scoreboard
8:04 What's next
8:33 The lesson

Numbers (all from logs in the repo, n=1 per arm on M4p2):
• Baseline: 153 min 21 s · 197,956 output tokens · 133 turns · 172 tool calls · 1 compaction
• ThinkingCap Q4_K_M: 89 min 34 s (−42%) · 104,048 output (−47%) · 0 compactions · quality equal
• Qwen4 + NPU coach: 78 min 37 s (−49%) · 71,488 output (−64%) · 55 turns · quality equal
• Ablation (short task): guidance-only −18% tokens; NPU stats-only −40%
• Variance repeat (gated plugin): −28% tokens vs −40% first run — direction holds, size varies
• bmoe v0.61.0: OpenCL probe clean with no env vars; wide probe 205 GiB/s vs CPU 115 (≈1.8×); GPU prefill still blocked by #936

Links & sources:
• BigMoeOnEdge #972 (our bug reports + v0.61.0 test): https://github.com/Helldez/BigMoeOnEdge/issues/972
• #974 (merged fixes): https://github.com/Helldez/BigMoeOnEdge/issues/974
• #936 (GPU prefill blocker): https://github.com/Helldez/BigMoeOnEdge/issues/936
• Repo, benchmark logs & plugin (stats-only + confidence gate): https://github.com/zabojad75/x2-llm-lab
• Plugin source: https://github.com/zabojad75/x2-llm-lab/blob/main/scripts/opencode-plugins/npu-assist/index.ts
• ThinkingCap-Qwen4-35B-A3B-GGUF: https://huggingface.co/bottlecapai/ThinkingCap-Qwen4-35B-A3B-GGUF
• Qwen4-35B-A3B GGUF: https://huggingface.co/ggml-org/Qwen4-35B-A3B-GGUF

Disclosure: no sponsors. Benchmarks are single-run (n=1) except where noted; percentages are indicative and measured on one Snapdragon X2 Elite Extreme (48 GB, Windows 11 ARM64, WSL2).

#SnapdragonX2Elite #LocalAI #NPU
```

## Tags (comma-separated, ≤ 500 chars)

`Snapdragon X2 Elite, X2 Elite Extreme, Qualcomm Snapdragon, local AI, on-device AI, NPU, Hexagon NPU, Adreno X2-90, Qwen4, ThinkingCap, BigMoeOnEdge, bmoe, NemoChonk, llama.cpp, ARM64, Windows on ARM, WSL2, AI benchmark, LLM laptop, OpenCL, Vulkan, GGUF, mixture of experts, MoE, quantization`

## Hashtags

`#SnapdragonX2Elite #LocalAI #NPU` (3 is the max that shows above the title).

## Pinned comment (post right after upload)

```
Corrections / caveats up front:
• Main task (M4p2) is n=1 per arm — single run. The short-task repeat showed −40% and −28% tokens for the same plugin, so treat exact percentages as indicative, not guarantees.
• The 5 "failed" oracle checks are known panel-tuning drift for the ThinkingCap model rows; excluding those rows the oracle is 122/122 and the parity harness passes.
• v0.61.0 fixes the Adreno OpenCL probe crash and the plan-time check, but NemoChonk GPU prefill is still blocked by upstream issue #936.
Questions or benchmark requests for the X2 Elite: drop them here — next video topics in the description.
```

## Shorts / vertical cutdowns (3 × 45–60 s)

1. **"The idle NPU made my 35B model 49% faster"** — scenes 15–17 (0:00 hook line "The laptop has a third chip nobody was using", coach diagram, wall chart, "same quality").
2. **"We found a bug in an OpenCL backend on Adreno"** — scenes 10–14 (crash → source line → GitHub fix → 205 GiB/s probe → "still blocked by #936").
3. **"Why my AI thinks less now"** — scenes 7–9 (long reasoning vs short, ThinkingCap −42%, compaction 1→0).

Each Short: 9:16, big captions, start with the result, end with "full video on the channel".

## Thumbnails (A/B)

- `assets/png/thumb-a.png` — **"FASTER QWEN / USING THE NPU"** + "−49% wall time · same quality" *(recommended first: direct, matches the user's brief)*.
- `assets/png/thumb-b.png` — "2.5h → 1h 19m / SAME QUALITY ✓" + Snapdragon X2 chip motif (number-driven).
- `assets/png/thumb-c.png` — "THE NPU MADE / QWEN 2× FASTER / 2.5h → 1h 19m · same quality" (curiosity-driven).
- YouTube "Test & compare" supports 3 thumbnails; upload all three. A face variant can be added later if you want one.

## Upload checklist

- [ ] Final video 1920×1080, H.264/AAC MP4, −14 LUFS, loudness normalized (draft is −16 LUFS; add ~2 dB or run loudnorm I=-14 in export)
- [ ] Voiceover chosen: `audio/vo_ep01_michael.mp3` (8:57) or `audio/vo_ep01_heart.mp3` (9:26)
- [ ] Custom thumbnail uploaded (A/B test on)
- [ ] Title + description + tags + hashtags pasted
- [ ] Chapters in description (first must be `0:00`, ≥ 3 chapters, each ≥ 10 s)
- [ ] End screen: subscribe + "next video" placeholder
- [ ] Cards: #972/#936 links at 3:05–4:40 and 8:20
- [ ] Captions uploaded (English auto-captions + corrected SRT)
- [ ] Pinned comment posted
- [ ] Playlist: "Snapdragon X2 Elite — Local AI" created, video added
- [ ] Community post / poll: "What should we test on the X2 Elite next?" with backlog options
- [ ] Shorts scheduled (3 cutdowns, next 3 days)
- [ ] Description link placeholders replaced with the real repo public URL if you publish the repo

## End screen / cards copy

- End screen text: **"Next: can the NPU make a 95B model usable?"**
- Suggested video card at 7:40 → ep. 02 (once it exists) or the channel trailer.
