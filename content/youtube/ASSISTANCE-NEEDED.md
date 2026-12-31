# Status & what's left for you

## Done locally (2026-12-30)

- **Channel name set: X2 LLM Lab.** All assets and docs renamed (`X2 LLM LAB` footer, avatar, banner).
- **TTS voiceover generated locally** with Kokoro-82M via sherpa-onnx (CPU, 18 threads ~90 s per
  full read). Zero skipped words (custom lexicon generated from espeak for tech terms/plurals).
  - `ep01-faster-local-ai/audio/vo_ep01_michael.mp3` — male (`am_michael`), **8:57**, −16 LUFS
  - `ep01-faster-local-ai/audio/vo_ep01_heart.mp3` — female (`af_heart`), **9:26**, −16 LUFS
  - WAV masters + per-sentence clips + `timing_*.json`, 147-cue SRT captions for both voices.
- **Draft video rendered locally** (ffmpeg 7.0.2 static ARM64 installed at `~/.local/bin`):
  `ep01-faster-local-ai/draft/animatic_ep01_michael.mp4` — 8:57, 1080p30, all 33 card/chart cuts
  timed to the voiceover, −16 LUFS. No screen recordings yet.
- **Editor:** Clipchamp (native ARM64) — editing in progress. A conservative re-encode
  `draft/animatic_ep01_michael_clipchamp.mp4` is kept in the repo for import troubleshooting, and a
  **native ARM64 Shotcut 26.11.15** portable remains installed at
  `C:\Users\fabie\Apps\Shotcut-ARM64\Shotcut\shotcut.exe` (desktop shortcut "Shotcut ARM64") as fallback.
  The temporary Windows staging copy of the assets was removed to avoid duplicates; canonical files
  live in this repo. Full workflow in `channel/editing-guide.md`.
- **Thumbnails proposed (3 variants, 1280×720, 2× rendered)**:
  - `thumb-a.png` — "FASTER QWEN / USING THE NPU" + "−49% wall time · same quality" *(direct ask, recommended)*
  - `thumb-b.png` — "2.5h → 1h 19m / SAME QUALITY ✓" + chip motif (number story)
  - `thumb-c.png` — "THE NPU MADE / QWEN 2× FASTER / 2.5h → 1h 19m · same quality"
- **Repo sanitized for public release**: removed local admin password and personal email from
  `STATUS.md` **including git history** (filter-branch rewrite, 22 commits; hashes changed).
  Secret scan over tracked files + full history: no API keys/tokens/private keys found. Untracked
  Vast.ai billing/account JSON (with personal email) and other scratch artifacts are ignored and
  **not** committed. Public GitHub repo: **https://github.com/zabojad75/x2-llm-lab** (visibility PUBLIC;
  description: local AI on Snapdragon X2 Elite — benchmarks, Rust panel, NPU/GPU experiments, kit).

## What I need from you (tomorrow)

1. **Pick the voice** — listen to `audio/vo_ep01_michael.mp3` vs `audio/vo_ep01_heart.mp3`
   (or ask for another Kokoro voice id; regeneration takes ~90 s + ~20 s draft render).
2. **Pick the thumbnail** — A, B or C (or ask for a variant; B uses the chip motif, A/C are text-led).
3. **Optional b-roll** (~20–30 min with OBS; `shotlist.md` has exact commands): tokens/log
   scrolling (C01), GitHub issues #972/#974/#936 (C05), `--plan-only` output (C06), plugin log
   during a tiny run (C07), stack-abort stats (C08), plugin code + config (C10). Drop into
   `ep01-faster-local-ai/raw/` with those names. The draft is publishable without them, but
   screen recordings will lift retention.
4. **YouTube channel setup** (your account):
   - Create channel **X2 LLM Lab**; handles to try: `@x2llmlab`, `@x2llm_lab`, `@x2llmlabai`.
   - Upload `channel/assets/png/avatar.png` and `banner.png`.
   - Paste About text from `channel/positioning.md`; add channel keywords.
   - Create playlist "Snapdragon X2 Elite — Local AI".
   - Upload the final video + metadata from `ep01-faster-local-ai/youtube-metadata.md`.
5. **Public repo** — confirm the repo name/visibility choice (already created public as
   `zabojad75/x2-llm-lab`; rename or delete if you prefer another name).

## What I can do next without waiting

- Build a Clipchamp-ready project or an OBS recording checklist walkthrough.
- Draft EP. 02 script from the NemoChonk/bmoe logs while #936 is open.
- Generate Shorts vertical renders (3 × 45–60 s) from the draft + captions.
- Make voice tuning variants (speed 0.95/1.05) or another Kokoro voice.
