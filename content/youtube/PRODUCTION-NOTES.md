# X2 LLM Lab — EP.01 production notes (single-file handoff)

**Date:** 2026-12-30/31
**Channel:** X2 LLM Lab (Snapdragon X2 Elite, local AI)
**Repo:** https://github.com/zabojad75/x2-llm-lab (public)
**Episode:** EP.01 — "We made a laptop AI twice as fast — without a GPU"

This is the one-stop record of how the video package was produced, with what tools, where every
file lives, what was decided, and what is left. It is written to be self-contained for a fresh
discussion thread.

---

## 1. Machine & environment

- Snapdragon X2 Elite Extreme, 18 cores, 48 GB shared memory, Adreno X2-90, Windows 11 ARM64.
- WSL2 Ubuntu ARM64 (`aarch64`), WSLg active (`DISPLAY=:0`, `WAYLAND_DISPLAY=wayland-0`).
- No NVIDIA; all media work done locally on the laptop CPU.
- Python 3.14 (system, in WSL) — no system pip; a venv was created at
  `content/youtube/.venv` (git-ignored).
- Node.js v22.22.1 / npm 9.2.0.
- CPU lane of the LLM stack stayed stopped; no benchmark state was changed.

---

## 2. What exists now (file map)

```
content/youtube/
├── README.md                          channel content index
├── ASSISTANCE-NEEDED.md               status: done locally / choices left for the user
├── PRODUCTION-NOTES.md                ← this file
├── .gitignore                         ignores venv, node_modules, raw/, WAVs, draft MP4s, work files
├── channel/
│   ├── positioning.md                 name, promise, audience, editorial rules, format, backlog (12 eps),
│   │                                  About text, 45 s trailer script, public repo link
│   ├── editing-guide.md               editor choice (Clipchamp native ARM64), Shotcut ARM64 fallback,
│   │                                  local ffmpeg/TTS workflow, import troubleshooting
│   └── assets/{svg,png}/              avatar.png (800×800), banner.png (2560×1440)
├── ep01-faster-local-ai/
│   ├── script.md                      9-min shooting script + fact-check appendix
│   ├── voiceover.txt                  VO-only text (1,338 words, 47 paragraphs)
│   ├── shotlist.md                    27-row timeline + exact terminal/PowerShell capture commands (C01–C10)
│   ├── youtube-metadata.md            5 titles, description, chapters (timed to draft), tags,
│   │                                  pinned comment, 3 Shorts, 3 thumbnails, upload checklist
│   ├── assets/
│   │   ├── svg/                       27 source SVGs (2× PNGs rendered from these)
│   │   └── png/                       title card, 8 chapter cards, 9 charts, baseline/v0.61/next cards,
│   │                                  end card, thumb-a/b/c (1280×720 → 2560×1440)
│   ├── audio/                         committed: vo_ep01_michael.mp3 (8:57), vo_ep01_heart.mp3 (9:26),
│   │                                  timing_*.json, captions_*.srt
│   │                                  local-only (ignored): *.wav, paragraphs_*/, sentences_*/,
│   │                                  normalized_text.txt, lexicon-custom.txt
│   ├── draft/                         local-only (ignored): animatic_ep01_michael.mp4 (8:57, 1080p30),
│   │                                  animatic_ep01_michael_clipchamp.mp4 (conservative re-encode, 32 MB),
│   │                                  cues_michael.json, cues_heart.json, slides_*.txt
│   └── raw/                           empty; place OBS captures here (C01…C10)
└── scripts/
    ├── gen_assets.py                  Python stdlib SVG generator for every card/chart/branding asset
    ├── svg_to_png.mjs                 sharp-based SVG→PNG converter (asset dirs only)
    ├── package.json / package-lock    npm run assets
    ├── tts_kokoro.py                  local Kokoro TTS + normalization + OOV-safe lexicon builder
    ├── build_animatic.py              timed slideshow + SRT builder (ffmpeg)
    ├── requirements-tts.txt           sherpa-onnx==2.0.4, numpy, piper-tts==1.9.3
    └── .gitignore                     node_modules
```

Committed through `94516d3` (main tracks `origin/main`).

---

## 3. Toolchain actually used

| Stage | Tool / version | How it was used |
|---|---|---|
| Research & content | This AI agent + repo logs | Script, VO, shot list, metadata, positioning derived from `benchmarks/nemochonk_local_2026-12-30/REPORT.md`, `benchmarks/nemochonk_local_2026-12-29/qwen4/`, `benchmarks/bmoe_v061_2026-12-30/` |
| Charts, slides, thumbs, branding | **Python 3** stdlib (`gen_assets.py`) → hand-written **SVG** | Everything is deterministic vector typography drawn from real numbers (no AI image generation) |
| SVG → PNG | **Node 22** + **`sharp`** (libvips/librsvg), density 144 → 2× PNG | `png/` outputs: 3840×2160 (thumbs 2560×1440, avatar 1600×1600). Fonts: DejaVu Sans / DejaVu Sans Mono |
| TTS engine | **Kokoro-82M multi-lang v1.0** via **`sherpa-onnx` 2.0.4** (CPU, 8 threads, `OfflineTts`) | 54 voices; used `am_michael` (sid 16) and `af_heart` (sid 0), speed 1.0, sample rate 24 kHz |
| Phonemizer for OOV lexicon | **`piper-tts` 1.9.3** (`EspeakPhonemizer`) + custom mapping | Kokoro's lexicon is missing plurals/tech terms; espeak-ng IPA was mapped to Kokoro phoneme alphabet and appended to a custom lexicon so **0 words are skipped** |
| Audio mastering | **ffmpeg 7.0.2 static ARM64** (johnvansickle build) at `~/.local/bin/ffmpeg` | `loudnorm=I=-16:TP=-1.5:LRA=11`, 48 kHz stereo, 160 kbps MP3; also WAV masters |
| Draft video | **ffmpeg** concat demuxer + libx264 + AAC, driven by `build_animatic.py` | 8:57, 1920×1080, 30 fps, −16 LUFS; 33 slides cut to VO timings |
| Conservative re-encode | ffmpeg | `animatic_ep01_michael_clipchamp.mp4`: H.264 High@4.0, yuv420p, 30 fps CFR, AAC-LC 48 kHz stereo, faststart, 32 MB |
| Captions | Python (`build_animatic.py`) | 147-cue SRT from TTS timing (approximate original-text timing; not Whisper) |
| Final edit | **Clipchamp** (pre-installed native Windows ARM64 app, v4.8.10320.0) | User edited/finished the video in Clipchamp |
| Fallback editor | **Shotcut 26.11.15 win_ARM** portable | Downloaded/extracted to `C:\Users\fabie\Apps\Shotcut-ARM64\Shotcut\shotcut.exe`, desktop shortcut "Shotcut ARM64"; not used in the end |
| Publishing | **git**, **`gh`** CLI, GitHub | History sanitized, public repo created and pushed |

**Not used:** ElevenLabs, Runway/Kling/Veo/Sora, Midjourney/Ideogram, Suno/Udio, Descript, CapCut,
DaVinci Resolve, stock footage/music. No screen captures (C01–C10) were recorded; the draft is
cards/charts + VO only.

---

## 4. Pipeline & exact reproduce steps

### 4.1 Numbers → charts/cards/branding

```bash
cd content/youtube/scripts
npm install
npm run assets          # python3 gen_assets.py && node svg_to_png.mjs
```

- `gen_assets.py` holds all data (M4p2 3-way, time split, ablation, variance, bugfix, GPU
  bandwidth, scoreboard, v0.61 card, next card, thumbnails, avatar/banner). Change numbers or
  the `brand` string there and rerun.
- `svg_to_png.mjs` walks `**/assets/svg/*.svg` and writes sibling `assets/png/*.png`.

### 4.2 Local TTS (Kokoro)

Model (not in repo):
`https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_0.tar.bz2`
(334 MB) extracted to `~/.cache/x2lab-tts/kokoro-multi-lang-v1_0/`.

Python env (git-ignored `content/youtube/.venv`):
```bash
python3 -m venv content/youtube/.venv
content/youtube/.venv/bin/pip install -r content/youtube/scripts/requirements-tts.txt
```

Generate:
```bash
cd content/youtube
.venv/bin/python scripts/tts_kokoro.py --text ep01-faster-local-ai/voiceover.txt \
    --out-dir ep01-faster-local-ai/audio --voice-id 16 --voice-name michael
# female alternative: --voice-id 0 --voice-name heart
```
- ~90 s synthesis per full voiceover on CPU (RTF ≈ 0.16).
- `normalize_text()` expands numbers, symbols, acronyms and names (`Qwen4` → "Kwen four",
  `GPU` → "G P U", `GPUOpenCL` → "G P U Open C L", `BigMoeOnEdge` → "Big Moe On Edge",
  `NemoChonk` → "Nemo Chonk", `M4p2` → "M four P two", `X2` → "X two", `GiB/s` →
  "gigabytes per second", `v0.61.0` → "version zero point six one", strips smart quotes and
  rephrases possessives).
- `build_custom_lexicon()` finds words missing from the Kokoro US/GB lexicons and converts
  espeak-ng IPA (`piper-tts`) to Kokoro symbols (`eɪ→A`, `aɪ→I`, `oʊ→O`, `aʊ→W`, `ɔɪ→Y`,
  `tʃ→ʧ`, `dʒ→ʤ`, drops length marks). 19 custom entries (tokens, minutes, kwen, nemo, chonk,
  adreno, etc.) → **0 OOV skips**.
- Output: `vo_ep01_<name>.wav`, per-paragraph/per-sentence WAVs, `timing_<name>.json` (135
  sentence entries with start/end), `lexicon-custom.txt`, `normalized_text.txt`.

The final MP3s were loudness-normalized with ffmpeg:
```bash
ffmpeg -i vo_ep01_michael.wav -af "loudnorm=I=-16:TP=-1.5:LRA=11" \
  -ar 48000 -ac 2 -c:a libmp3lame -b:a 160k vo_ep01_michael.mp3
```

### 4.3 Draft animatic + captions

```bash
cd content/youtube
.venv/bin/python scripts/build_animatic.py --voice michael
```
- 33 cues (`build_animatic.py` `CUES`) map sentence index ranges in `timing_michael.json` to PNG
  assets; slide boundaries come straight from sentence start times.
- Writes `draft/slides_*.txt`, `draft/cues_*.json`, `audio/captions_ep01_*.srt` (147 cues from
  original `voiceover.txt` with per-paragraph proportional timing), then runs ffmpeg:
  concat images → `scale=1920:1080`, libx264 `veryfast`/`stillimage`, 30 fps, AAC 192k 48 kHz
  stereo, `loudnorm=I=-16:TP=-1.5:LRA=11`, `+faststart`.
- Conservative re-encode for editor import:
  `ffmpeg -i draft/animatic_ep01_michael.mp4 -c:v libx264 -preset fast -crf 20 -profile:v high
  -level 4.0 -pix_fmt yuv420p -r 30 -g 60 -c:a aac -b:a 192k -ar 48000 -ac 2 -movflags +faststart
  draft/animatic_ep01_michael_clipchamp.mp4`
- Static ffmpeg install (user-local):
  `https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-arm64-static.tar.xz` →
  `~/.local/bin/ffmpeg` and `~/.local/bin/ffprobe`.

### 4.4 Editing in Clipchamp — what happened

- Clipchamp initially did not recognize the MP4; likely causes were the WSL path
  (`\\wsl.localhost\...` breaks the Store file picker) and/or the very low-bitrate slideshow
  encode. Fix: temporary copy to `C:\Users\fabie\Videos\X2LLMLab_EP01\` plus the conservative
  re-encode (`animatic_ep01_michael_clipchamp.mp4`), with a 10 s test clip.
- **User managed to edit in Clipchamp.** The temporary Windows staging folder was then deleted at
  the user's request (no duplicates; canonical files live in this repo). References were removed
  from docs in commit `94516d3`.
- Native ARM64 Shotcut remains installed as a fallback at
  `C:\Users\fabie\Apps\Shotcut-ARM64\Shotcut\shotcut.exe` (desktop shortcut "Shotcut ARM64").

---

## 5. Editorial / creative decisions (for discussion)

- **Channel name:** X2 LLM Lab. Handles suggested: `@x2llmlab`, `@x2llm_lab`, `@x2llmlabai`.
- **Language/tone:** plain, calm, first-person plural; explain jargon once; no hype; every screen
  number traceable to a log; say "n=1" where true.
- **Visual identity:** dark navy gradient, cyan `#22d3ee` accent, lime `#a3e635` for the win,
  amber `#fbbf24` for caveats; DejaVu Sans Bold / Mono; dot grid; "X2 LLM LAB" footer.
- **Thumbnails (3 variants):**
  - A `thumb-a.png`: "FASTER QWEN / USING THE NPU" + "−49% wall time · same quality" (recommended,
    matches user's brief; duplicates the −49% badge on purpose)
  - B `thumb-b.png`: "2.5h → 1h 19m / SAME QUALITY ✓" + X2 chip motif
  - C `thumb-c.png`: "THE NPU MADE / QWEN 2× FASTER / 2.5h → 1h 19m · same quality"
- **Voiceover:** two local TTS voices prepared so the user can pick:
  `am_michael` (male, 8:57) and `af_heart` (female, 9:26). The draft uses michael.
- **Story structure (33 slides):** cold open → setup/baseline → dead-end (Strata) → ThinkingCap
  (−42%) → MTP side note → bmoe/OpenCL detour (v0.61.0 fixes confirmed, #936 blocks GPU prefill) →
  NPU coach (−49%/−64%) → honest tests (ablation, stack abort, variance, trap, Glimmer) →
  scoreboard → next steps → lesson.
- **Key numbers used:** M4p2 stock 153 min/198K out/133 turns; ThinkingCap 90 min/−42%; NPU coach
  79 min/−49%, 71.5K out/−64%, 55 turns; ablation guidance −18% vs NPU stats −40%; variance −40%
  and −28%; bugfix trap 82 s vs 157 s both 6/6; bmoe GPUOpenCL probe 205 GiB/s vs CPU 115 (~1.8×),
  still blocked by #936.
- **Chapters in metadata** are timed to the michael draft: 0:00, 0:29, 1:31, 1:52, 3:05, 4:47,
  5:53, 7:27, 8:04, 8:33.
- **Repo hygiene before public release:** removed local admin password + personal email from
  `STATUS.md` and rewrote all 22 commits (`git filter-branch`); hashes changed. Secret scan over
  tracked files + full history clean. Untracked Vast.ai account/billing JSON (personal email) is
  git-ignored and not published. Added ignores for Vast snapshots and audio/draft work files.
  Public repo created at https://github.com/zabojad75/x2-llm-lab (main pushed).

---

## 6. Open items / possible next steps

1. Pick voice (`vo_ep01_michael.mp3` vs `vo_ep01_heart.mp3`); draft currently michael.
2. Pick thumbnail A/B/C (or request variants).
3. Optional b-roll captures (C01–C10 in `shotlist.md`) to lift retention; raw folder is `raw/`.
4. YouTube setup: create channel X2 LLM Lab, upload avatar/banner, paste About, create playlist
   "Snapdragon X2 Elite — Local AI", upload final video + `youtube-metadata.md` fields, captions.
5. EP.02 backlog item: "Can the NPU make a 95B model usable?" — waiting on bmoe issue #936;
   EP.03 ("NPU as coach"), EP.05/06 (NemoChonk, Vulkan 0.5× host) can be scripted from existing logs.
6. Possible future extras: Shorts vertical renders (3 cutdowns outlined in metadata), corrected
   SRT review, final audio at −14 LUFS for YouTube (draft is −16 LUFS; add ~2 dB or rerun loudnorm).
7. Unrelated pre-existing dirty/untracked scratch in the repo (docs/BENCHMARKS.md, panel files,
   run/jobs*.jsonl, Dec 27–28 benchmark artifacts, TODO.md) was **not** committed/pushed.

---

## 7. Quick reference: paths & URLs

- Public repo: https://github.com/zabojad75/x2-llm-lab
- Episode folder: `content/youtube/ep01-faster-local-ai/`
- Voiceovers: `content/youtube/ep01-faster-local-ai/audio/vo_ep01_{michael,heart}.mp3`
- Draft animatic (local, not committed): `content/youtube/ep01-faster-local-ai/draft/animatic_ep01_michael.mp4`
- Clipchamp-safe draft: `.../draft/animatic_ep01_michael_clipchamp.mp4`
- Kokoro model cache: `~/.cache/x2lab-tts/kokoro-multi-lang-v1_0/` (384 MB)
- Python env: `content/youtube/.venv/`
- ffmpeg: `~/.local/bin/ffmpeg`, `~/.local/bin/ffprobe`
- Shotcut ARM64 fallback: `C:\Users\fabie\Apps\Shotcut-ARM64\Shotcut\shotcut.exe`
- Upstream GitHub issues: Helldez/BigMoeOnEdge #972 (open), #974 (merged/closed), #936 (open)
- Repo commits: `9148475` (branding/TTS/draft/hygiene), `23a7a05` (repo link), `ca23047` (handles),
  `920f76e` (Clipchamp fallback), `94516d3` (remove Windows staging references)
