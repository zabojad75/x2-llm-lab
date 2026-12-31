# Editing guide — what runs on the Snapdragon X2 Elite laptop

**Short answer: use Clipchamp** — it is already installed on this laptop as a **native ARM64** app
(`Clipchamp.Clipchamp_4.8.10320.0_arm64`, Windows 11 built-in), free 1080p export, no watermark, and
it handles 1080p/4K images, MP3 voiceover, auto-captions and basic cuts/transitions. It is the
lowest-friction editor that definitely runs natively here.

| Tool | How to get it | Runs on X2 Elite? | Verdict |
|---|---|---|---|
| **Clipchamp** | Already installed (Windows 11) | **Yes — native ARM64** | **Recommended** for this video |
| Kdenlive | `winget install KDE.Kdenlive` (or Linux ARM64 package in WSL2 with WSLg, needs sudo) | Windows build via winget (ARM/emulation TBC); Linux ARM64 native via WSLg | Best free advanced option if Clipchamp feels limited |
| Shotcut | `winget install Meltytech.Shotcut` | Windows build (emulation TBC) | Fallback |
| DaVinci Resolve | — | **No native Windows ARM64 build** | Skip |
| CapCut | — | No verified ARM64 build | Skip |
| ffmpeg 7.0.2 static ARM64 | already at `~/.local/bin/ffmpeg` | Yes — native | Used for the draft animatic + audio conversion |

> The draft animatic was rendered locally with ffmpeg (installed at `~/.local/bin/ffmpeg` /
> `ffprobe`). That means you can also re-render a slideshow draft any time without an editor.

## Already produced locally (ready to use)

In `content/youtube/ep01-faster-local-ai/`:

- `draft/animatic_ep01_michael.mp4` — **8:57, 1920×1080, 30 fps, AAC 48 kHz stereo**, 18 MB.
  Complete timed-cuts draft: all 33 card/chart cuts synced to the voiceover, loudness normalized
  to −16 LUFS. **No screen recordings yet** — it's the pacing/review reference and a usable
  faceless first cut if you publish without b-roll.
- `audio/vo_ep01_michael.mp3` — male voice (Kokoro `am_michael`, speed 1.0), 8:57, −16 LUFS.
- `audio/vo_ep01_heart.mp3` — female voice (Kokoro `af_heart`, speed 1.0), 9:26, −16 LUFS.
  Same script; pick whichever you prefer. WAV masters are alongside (`*.wav`, not committed) and
  per-sentence clips in `audio/sentences_*`.
- `audio/captions_ep01_michael.srt` / `_heart.srt` — 147 caption cues timed to the voiceover
  (import into Clipchamp or upload to YouTube; fix glossary terms after auto-caption if needed).
- `draft/cues_michael.json` — 33-row slide/cut timeline (start, duration, asset) used by the
  draft. `shotlist.md` tells you which raw clip replaces/augments each slide.
- `scripts/tts_kokoro.py` — regenerate the voiceover with another voice id/speed
  (`.venv/bin/python scripts/tts_kokoro.py --text ... --voice-id 16 --voice-name michael`).
- `scripts/build_animatic.py` — rebuild the draft slideshow after changing charts or voice.

## If Clipchamp won't import the MP4

Two likely causes and fixes, both already handled:

1. **WSL paths** — Clipchamp is a Store app and the file picker can fail on `\\wsl.localhost\...`.
   Everything is staged on the Windows drive at **`C:\Users\fabie\Videos\X2LLMLab_EP01\`**
   (`assets/`, `audio/`, `captions/`, `draft/`, `thumbnails/`). Import from there.
2. **Codec/container quirk** — a conservative re-encode is provided:
   `draft/animatic_ep01_michael_clipchamp.mp4` (H.264 High@4.0, yuv420p, 30 fps CFR,
   AAC-LC 48 kHz stereo, faststart, 32 MB). There is also a 10 s test clip
   `draft/clipchamp_test_10s.mp4` to check import quickly.

If Clipchamp still refuses video files on this ARM64 install, use the **native ARM64 Shotcut**
portable installed for you at:

```
C:\Users\fabie\Apps\Shotcut-ARM64\Shotcut\shotcut.exe
```

(desktop shortcut "Shotcut ARM64"; Shotcut 26.11.15 win_ARM build → File → Open File →
`animatic_ep01_michael_clipchamp.mp4`, then export H.264 MP4 1080p). It reads the same PNGs,
MP3s, MP4s and SRT captions from `C:\Users\fabie\Videos\X2LLMLab_EP01\`. As a last resort,
I can assemble the final video straight from raw clips with ffmpeg — no GUI needed.

## Clipchamp workflow (about 30–45 min)

1. Open **Clipchamp** (Start menu). Create a new 16:9 video.
2. Import:
   - the voiceover MP3 you chose (`vo_ep01_michael.mp3` or `vo_ep01_heart.mp3`),
   - all PNGs from `ep01-faster-local-ai/assets/png/` (skip `thumb-*`),
   - any raw screen recordings you make (see `shotlist.md`; filenames `C01`…`C10`).
3. Drop the voiceover on the timeline. Place the visual cards/charts at the times in
   `draft/cues_michael.json` (or simply open `draft/animatic_ep01_michael.mp4` in a preview window
   side by side and mirror its cuts). Each entry is `{start, duration, asset}`.
4. Optional b-roll: place each raw clip **on top of** the matching chart/card during its scene
   (shotlist has the row → asset mapping). Keep cards underneath so nothing breaks if a clip is
   short; picture-in-picture or full-screen cut works.
5. Titles/transitions: the chapter cards already act as scene transitions — use a 0.2–0.3 s
   cross-dissolve between slides (Clipchamp: transition → Dissolve). Optional subtle zoom
   (100% → 104%) on chart slides.
6. Captions: use Clipchamp auto-captions (English) or import the SRT; correct:
   `Qwen4`, `ThinkingCap`, `BigMoeOnEdge`, `NemoChonk`, `Adreno`, `X2-90`, `Hexagon`,
   `GiB/s`, `#936`, `#972`, `#974`, `M4p2`, `Kokoro` (not in script), `v0.61.0`.
7. Music: low ambient bed (YouTube Audio Library / Pixabay), duck to about −24 LUFS under voice.
   The voice is already −16 LUFS.
8. Export: **1080p MP4, 30 fps**, standard quality. Expected size ~100–250 MB. Upload with
   `youtube-metadata.md`.

### If you prefer a desktop NLE

- **Kdenlive** — `winget install KDE.Kdenlive` on Windows, or `sudo apt install kdenlive` in WSL2
  (WSLg is active, `DISPLAY=:0`). Native Linux ARM64 build is in Ubuntu 25.12 repos if you want to
  run it under WSLg; it can open the PNGs/SRT/MP3 and export 1080p. Heavier than Clipchamp for a
  slideshow-style video.
- **Shotcut** — `winget install Meltytech.Shotcut`; similar capability.

### Re-render the draft locally with ffmpeg (no GUI)

```bash
cd /home/fabien/llmnpu/content/youtube
# 1. (optional) regenerate charts if numbers/branding change
cd scripts && npm run assets && cd ..
# 2. rebuild the animatic from timing_michael.json + assets/png
.venv/bin/python scripts/build_animatic.py --voice michael
# output: ep01-faster-local-ai/draft/animatic_ep01_michael.mp4
```
