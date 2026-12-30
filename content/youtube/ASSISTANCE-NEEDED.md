# What I need from you (and what is already done)

## Already prepared (no input needed)

- **Channel concept & identity**: `channel/positioning.md` (name, promise, audience, rules, pillars, backlog of 12 videos, About text).
- **Branding assets**: `channel/assets/png/avatar.png` (800×800), `channel/assets/png/banner.png` (2560×1440).
- **Channel trailer script**: 45 s, in `channel/positioning.md`.
- **Episode 1 full package** (`ep01-faster-local-ai/`):
  - `script.md` — 9-minute shooting script with visuals and fact-check appendix.
  - `voiceover.txt` — VO only, ready to paste into TTS or read aloud (~9 min).
  - `shotlist.md` — 27-row timeline, exact terminal commands for every screen capture.
  - `youtube-metadata.md` — titles, description, chapters, tags, pinned comment, 3 Shorts, upload checklist.
  - **26 ready PNG/SVG assets**: title card, 8 chapter cards, 9 data charts, baseline/v0.61/next cards, end card, 2 thumbnails, avatar, banner.
- **Regenerate everything** after any number/name change:
  ```bash
  cd content/youtube/scripts
  npm install          # once (sharp)
  npm run assets       # python3 gen_assets.py && node svg_to_png.mjs
  ```

## Decisions I need from you (with my recommendation)

1. **Channel name** — recommend **X2 Lab** (`@x2lab`). Alternatives in `channel/positioning.md`. Assets already say "X2 LAB"; tell me if you want another and I'll regenerate.
2. **Voice** — do you want to record the VO yourself (best for a tech channel), or use TTS? If TTS: local free **Kokoro/Piper** or paid **ElevenLabs** (calm documentary voice). Either way `voiceover.txt` is ready.
3. **Editing tool** — recommend **DaVinci Resolve** (free) or **CapCut** (fastest). I can supply an edit plan/captions once the raw clips exist.
4. **Thumbnail direction** — A (`thumb-a.png`, number-driven "2.5h → 1h 18m") or B (`thumb-b.png`, curiosity "THE NPU IS THE SECRET")? Both are ready for YouTube's 3-way test. Do you want to be on the thumbnail or stay faceless?
5. **Publish the repo?** — if yes, send the public URL and I'll fill it into the descriptions; if no, we keep "links in description" pointing at the GitHub issues.

## Footage I need you to record (~60–90 min total with OBS)

Follow `ep01-faster-local-ai/shotlist.md`. Minimum viable set (6 clips, ~20 min):

- [ ] **C01** tokens streaming / session log scrolling (15–30 s)
- [ ] **C05** GitHub issues #972 / #974 / #936 in a browser (30–45 s)
- [ ] **C06** bmoe v0.61.0 `--plan-only` output in PowerShell (or `plan_noenv.txt` lines) (20 s)
- [ ] **C07** plugin log during a tiny opencode run (needs CPU lane start/stop commands — already in the shotlist) (30–60 s)
- [ ] **C08** stack-abort stats (10 s)
- [ ] **C10** plugin code + config + `git log` (15 s)

Optional b-roll: **C02** laptop/Task Manager (48 GB), **C03** Strata supported-platforms page, **C04** long-vs-short reasoning panes, **C09** Glimmer abort stats.

Drop the files in `content/youtube/ep01-faster-local-ai/raw/` using the names from the shotlist. Then tell me and I can:
- check each clip against the script timing and adjust,
- write a concrete edit decision list (which asset over which clip, cut points),
- prepare corrected caption (SRT) text for Whisper output,
- generate more thumbnail variants or Short scripts.

## Voiceover I need from you (one of)

- [ ] Record `voiceover.txt` yourself → save `raw/vo_ep01.wav` (or mp3), **or**
- [ ] Tell me which TTS to target and provide the audio file (I can't run a voice model on this machine without installing one first — say the word if you want me to try local Kokoro/Piper).

## Channel setup checklist (your YouTube account)

- [ ] Create channel "X2 Lab" with handle (if free; otherwise `@x2labai` or `@snapdragonx2lab`).
- [ ] Upload `channel/assets/png/avatar.png` and `banner.png` (in Studio → Customization → Branding).
- [ ] Paste About text from `channel/positioning.md`, add channel keywords.
- [ ] Create playlist **"Snapdragon X2 Elite — Local AI"**.
- [ ] Upload EP. 01 video, paste metadata from `youtube-metadata.md`, schedule/publish.

## What I can do next without waiting for you

- Write the edit decision list (EDL) in advance for the assumed clip lengths.
- Draft EP. 02 ("Can the NPU make a 95B model usable?") script from the bmoe/NemoChonk logs while #936 is open.
- Generate a rough SRT skeleton from `voiceover.txt` (timings approximate until audio exists).
- Make thumbnail variants C/D and Shorts cover frames.
- Add a simple "channel launch" community post / first-video description.
