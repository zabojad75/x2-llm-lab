# X2 LLM Lab — YouTube channel content

Public repo: https://github.com/zabojad75/x2-llm-lab

Channel about **local AI on Snapdragon X2 Elite**. Everything here is derived from the benchmark logs in `benchmarks/` and the plugin/commits in this repo.

```
content/youtube/
├── README.md                     ← this file
├── ASSISTANCE-NEEDED.md          ← decisions + footage/voice items needed from you
├── PRODUCTION-NOTES.md           ← single-file record: tools, pipeline, decisions, state, next steps
├── channel/
│   ├── positioning.md            ← name, promise, audience, format, backlog, trailer script, About text
│   ├── editing-guide.md          ← editor choice (Clipchamp, native ARM64), local TTS/draft workflow
│   └── assets/{svg,png}/         ← avatar.png (800×800), banner.png (2560×1440)
├── ep01-faster-local-ai/
│   ├── script.md                 ← 9-min shooting script (VO + visuals + fact-check)
│   ├── voiceover.txt             ← VO-only text for TTS/reading
│   ├── shotlist.md               ← 27-row timeline + exact recording commands
│   ├── youtube-metadata.md       ← titles, description, chapters, tags, pinned comment, Shorts, checklist
│   ├── audio/                    ← TTS voiceovers (michael 8:57, heart 9:26), timing JSON, SRT captions
│   ├── draft/                    ← animatic_ep01_michael.mp4 (8:57, 1080p30, local ffmpeg draft)
│   ├── raw/                      ← your OBS screen captures (C01…C10)
│   └── assets/{svg,png}/         ← cards/charts/thumbnails (27 SVG → PNG at 2×)
└── scripts/
    ├── gen_assets.py             ← regenerates every SVG from the numbers in the reports
    ├── svg_to_png.mjs            ← converts SVG → PNG via sharp
    ├── package.json              ← `npm run assets` does both
    └── .gitignore                ← ignores node_modules
```

## Regenerate assets

```bash
cd content/youtube/scripts
npm install
npm run assets
```

Edit numbers in `gen_assets.py` (or the `DATA` rows in the functions) if a benchmark is repeated.

## Asset inventory — EP. 01

All PNGs are rendered from 1920×1080 SVG at 2× (3840×2160; thumbnails 2560×1440; avatar 1600×1600) so you can zoom/punch in on a 1080p timeline.

| File (PNG) | Use |
|---|---|
| `title-card.png` | cold open / hook |
| `chapter-01-setup.png` … `chapter-08-next.png` | section dividers |
| `card-baseline.png` | baseline 153 min / 198K tokens stats |
| `chart-m4p2-wall.png` | 153.4 → 89.6 → 78.6 min |
| `chart-m4p2-tokens.png` | 198K → 104K → 71.5K output tokens |
| `chart-m4p2-turns.png` | 133 → 106 → 55 turns |
| `chart-time-split.png` | decode / prefill / tools per run |
| `chart-ablation.png` | guidance vs NPU stats vs both (smoke C1) |
| `chart-variance.png` | stats-only −40% vs −28% repeat |
| `chart-bugfix.png` | trap task: 82 s vs 157 s, both 6/6 |
| `chart-gpu-bw.png` | GPUOpenCL 205 vs CPU 115 GiB/s |
| `card-v061.png` | bmoe v0.61.0 fixes confirmed / #936 blocked |
| `chart-scoreboard.png` | keep vs drop/wait |
| `card-next.png` | next three experiments |
| `end-card.png` | close |
| `thumb-a.png` / `thumb-b.png` / `thumb-c.png` (1280×720) | 3 thumbnail variants (A/B/C) |

Channel: `channel/assets/png/avatar.png` (800×800), `banner.png` (2560×1440).

## Grounding / sources

- `benchmarks/nemochonk_local_2026-12-30/REPORT.md` — ThinkingCap, NPU coach, ablation, stack, variance, bugfix, Glimmer.
- `benchmarks/nemochonk_local_2026-12-29/qwen4/` — stock Qwen4 baseline (M4p2).
- `benchmarks/bmoe_v061_2026-12-30/` — v0.61.0 `--plan-only` logs (`plan_noenv.txt`, `plan_vkenv.txt`).
- `scripts/opencode-plugins/npu-assist/index.ts` — operational plugin.
- Upstream: Helldez/BigMoeOnEdge #972 (open), #974 (merged), #936 (open).
