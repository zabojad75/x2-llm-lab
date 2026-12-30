# Channel strategy — X2 LLM Lab

## Name & handle

- **Recommended:** **X2 LLM Lab** — short, says "lab/benchmarks", scales beyond one chip generation.
- Alternatives: "Snapdragon X2 LLM Lab" (most searchable), "X2 Diaries", "On-Device X2", "Elite Bench".
- Handle suggestions: `@x2lab`, `@x2lab.ai`, `@snapdragonx2lab`.
- Channel keywords (YouTube settings → keywords): `Snapdragon X2 Elite, X2 Elite Extreme, Qualcomm, local AI, NPU, Adreno, Windows on ARM, WSL2, llama.cpp, on-device AI`.
- All assets use **X2 LLM LAB**; to rename, change the `brand` strings and regenerate (`content/youtube/scripts/`).

## One-line promise

**"Real benchmarks, clear wins, and honest numbers for local AI on the Snapdragon X2 Elite."**

## Why this channel can work

- There is almost no hands-on content about the X2 Elite Extreme yet — especially not reproducible local-AI benchmarks.
- Most local-AI YouTube is NVIDIA/CUDA or Apple Silicon. Snapdragon X2 is a genuinely underserved niche with a growing audience of early laptop owners and ARM developers.
- We have a rare asset: a real X2 Elite Extreme (48 GB) with logs, repos and upstream GitHub issues. Every video can be "we measured it on real hardware and here's the file".

## Audience

1. People who just bought (or are considering) a Snapdragon X2 Elite laptop and want to know what it can actually run.
2. Developers/enthusiasts running local LLMs on ARM64 Windows/WSL2.
3. Open-source followers interested in llama.cpp / OpenCL / Vulkan / NPU backends on Adreno/Hexagon.
4. Hardware-curious viewers who like "can this laptop do X?" stories.

## Editorial rules (also the differentiator)

1. **Show the log.** Every number on screen is traceable to a file or command.
2. **Say n=1 when it is n=1.** No fake precision.
3. **Quality bar always.** Speedups only count if the task still passes the same checks.
4. **Report the failures.** Dead ends and aborted experiments are part of the story (and get the best comments).
5. **Plain language first.** Explain jargon once, simply (prefill, MoE, NPU) — never talk down.
6. **No hype thumbnails that lie.** Big numbers must be the real measured numbers.

## Format

- **Main videos:** 8–10 minutes, faceless explainer: screen captures + data cards + narration.
- **Cadence:** every 1–2 weeks (one flagship benchmark + one smaller deep dive per month). Consistency beats volume.
- **Shorts:** 3 vertical cutdowns (45–60 s) per main video, released over the following week.
- **Community:** one poll per episode ("what should we test next?").

## Visual identity

Defined in `content/youtube/scripts/gen_assets.py` (regenerate everything with `npm run assets` in `content/youtube/scripts/`).

| Token | Hex | Use |
|---|---|---|
| Background | `#070b14` → `#0e1524` | slides, cards |
| Panel | `#121c31` | chart tracks, cards |
| Text | `#f1f5f9` | headlines |
| Muted | `#94a3b8` | secondary text |
| Cyan | `#22d3ee` | channel accent, ThinkingCap/secondary wins |
| Lime | `#a3e635` | **the win** / highlighted bar |
| Amber | `#fbbf24` | caveats, "not yet" |
| Red | `#f87171` | baseline/down numbers |

- Font: DejaVu Sans Bold for headlines, DejaVu Sans Mono for big stats (rendered via `sharp`; swap in Inter + JetBrains Mono in the editor if you want a more produced look).
- Chapter cards: `PART NN` kicker, big title, subtitle, lime underline.
- Thumbnail formula: **big real number or clear claim + 3–5 word stake + chip/hardware cue**; lime for the win, white for contrast. EP.01 variants: `thumb-a` "FASTER QWEN USING THE NPU" (recommended), `thumb-b` "2.5h → 1h 19m", `thumb-c` "THE NPU MADE QWEN 2× FASTER".
- Channel assets: `channel/assets/png/avatar.png` (800×800), `channel/assets/png/banner.png` (2560×1440, safe area centered).

## Voice & tone

- Calm, curious, engineering-minded. First-person plural ("we tested").
- Short sentences. One idea per sentence.
- Never oversell: "down 49 percent on this task, n equals one" beats "up to 2× faster!!".
- The catchphrase to close episodes: **"Same quality. Half the time. On a laptop."**

## Content pillars

1. **Can it run X?** — local models on the X2 Elite (Qwen4, NemoChonk, Glimmer, small models).
2. **Chip anatomy** — CPU vs Adreno GPU vs Hexagon NPU, OpenCL/Vulkan/Hexagon, what each is good at.
3. **Upstream open source** — bugs found and fixed in llama.cpp / BigMoeOnEdge / Adreno OpenCL, tested on real hardware.
4. **Practical guides** — build llama.cpp on ARM64, WSL2 setup, tuning flags, KV cache quant, battery/thermals.
5. **Reality checks** — what Qualcomm/driver updates actually change, comparison with expectations.

## Channel description (YouTube "About", ≤ 1000 chars)

```
X2 LLM Lab is about local AI on the Snapdragon X2 Elite — real benchmarks, clear wins, and honest numbers.

We run LLMs on a Snapdragon X2 Elite Extreme laptop (48 GB, Adreno X2-90, Hexagon NPU), measure what actually helps, and publish the logs, settings and open-source fixes behind every video.

No NVIDIA. No cloud. Same quality, or it doesn't count.

Ep. 01: we cut a 2.5-hour local coding task to 79 minutes using a shorter-reasoning fine-tune and a tiny NPU "coach" — and confirmed two OpenCL fixes upstream in BigMoeOnEdge v0.61.0.

Subscribe if you want to know what this laptop can really do.
```

## Trailer script (40–45 s, faceless)

**0:00** `[title-card.png]` **VO:** "This is a Snapdragon X2 Elite laptop. No NVIDIA. No cloud."

**0:06** `[card-baseline.png]` **VO:** "We asked it to build a real coding project. It took two and a half hours and two hundred thousand tokens."

**0:14** `[chart-m4p2-wall.png]` **VO:** "Then we made it twice as fast — with the same quality."

**0:21** `[chapter-05-npu.png + coach diagram]` **VO:** "Not with a bigger GPU. With the NPU nobody was using, acting as a tiny coach."

**0:30** `[card-v061.png]` **VO:** "And we found real bugs in the GPU stack, reported them, and tested the fixes on this exact laptop."

**0:37** `[avatar/banner + end-card.png]` **VO:** "X2 LLM Lab. Benchmarks, hacks, honest numbers — local AI on the Snapdragon X2 Elite. Full story in episode one."

## Video backlog (next 12)

| # | Working title | Hook | Pillar | Status |
|---|---|---|---|---|
| Ep. 01 | We made a laptop AI twice as fast — without a GPU | 153 min → 79 min, same quality | Benchmarks | **Package ready** |
| Ep. 02 | Can the NPU make a 95B model usable? | NemoChonk GPU prefill waiting on bmoe #936 | Can it run X | Waiting on #936 |
| Ep. 03 | NPU as a coach: how a 1.2B model saves a 35B model | 3 questions per turn, 186 ms median | Chip anatomy | Can start from Ep.01 assets |
| Ep. 04 | GPU vs CPU vs NPU on the X2 Elite: what each chip is actually good at | 205 vs 115 GiB/s, but prefill matters | Chip anatomy | Draft from bmoe data |
| Ep. 05 | Running 95B on a 48 GB laptop: streaming experts explained | BigMoeOnEdge + disk/GPU streaming | Can it run X | Ready (baseline + bmoe trial logs) |
| Ep. 06 | Why Vulkan is only 0.5× host speed on Adreno X2-90 | 58 vs 115 GiB/s probe, bf16 workaround | Reality check | Ready from bmoe logs |
| Ep. 07 | Build llama.cpp from source on Snapdragon X2 (Windows ARM64 guide) | MSVC/Clang quirks, -lmsvcrt hacks | Guide | Ready from `docs/` |
| Ep. 08 | The 5-step tuning checklist for local LLMs on X2 Elite | Threads, KV quant, MTP sidecar, ctx | Guide | Draft |
| Ep. 09 | What does an MTP sidecar actually do? | 72.6% acceptance, 10% decode gain, 32-byte alignment | Deep dive | Ready from Dec 30 data |
| Ep. 10 | Battery & thermals: an hour of local AI on the X2 Elite | Real power draw/loudness numbers | Reality check | Needs measurement session |
| Ep. 11 | WSL2 vs Windows native for local AI on ARM | Same model, same flags, two environments | Guide | Needs benchmark session |
| Ep. 12 | What I'd ask Qualcomm to fix (and what already works) | NPU tooling, OpenCL gaps, driver updates | Commentary | Draft after #936 |

## Repo / link plan

- Public repo: **https://github.com/zabojad75/x2-llm-lab** (sanitized: local password/email removed from STATUS.md + history, no keys/tokens; Vast.ai account snapshots excluded). Link it in descriptions and pinned comments.
- Every episode folder follows the same layout: `script.md`, `voiceover.txt`, `shotlist.md`, `youtube-metadata.md`, `assets/png/`. Future episodes can copy `ep01-faster-local-ai/` as a template and reuse the generator for new charts.
