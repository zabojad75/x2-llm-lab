# EP. 01 — Shot list & recording guide

Companion to `script.md`. Everything marked **ASSET** already exists in `assets/png/`.
Everything marked **CAPTURE** is a real screen recording you need to make (or I can cut around if you skip it).

The timestamps below are the shooting estimates; the TTS draft `draft/animatic_ep01_michael.mp4` (8:57) and `draft/cues_michael.json` give the exact per-slide cut points already aligned to the voiceover.

**Recording setup**
- OBS Studio, 1920×1080, 30 or 60 fps, MP4/MKV, separate clip per row below.
- Dark theme everywhere (terminal, editor, browser). Hide bookmarks bar, close notifications.
- Terminal font ≥ 18 pt. Browser zoom ~125 % so text survives mobile.
- Save raw clips to `content/youtube/ep01-faster-local-ai/raw/` with the filenames below.
- No secrets on screen: no API keys, no personal paths beyond `C:\Users\fabie` if you don't care.
- Machine quiet: CPU lane is currently **stopped**; only start it for clips C05/C06.

---

## Timeline

| # | Time | VO section | Visual | Type | Asset / filename |
|---|------|-----------|--------|------|------------------|
| 1 | 0:00–0:12 | Cold open | Title card, 2 s hold | ASSET | `assets/png/title-card.png` |
| 2 | 0:12–0:35 | Cold open | Tokens streaming in terminal (can be a 5× timelapse of `session.log`) | CAPTURE | `raw/C01_tokens_streaming.mp4` |
| 3 | 0:35–1:20 | Part 1 setup | Chapter card | ASSET | `assets/png/chapter-01-setup.png` |
| 4 | 0:50–1:20 | Parts of the laptop | Laptop/Task Manager b-roll showing 48 GB, Adreno GPU (optional) | CAPTURE | `raw/C02_hardware.mp4` |
| 5 | 1:05–1:20 | The baseline numbers | Baseline stats card | ASSET | `assets/png/card-baseline.png` |
| 6 | 1:20–1:45 | Part 2 dead end | Chapter card + Strata supported-platforms page (screenshot or scroll) | ASSET + CAPTURE | `chapter-02-deadend.png` + `raw/C03_strata_page.mp4` |
| 7 | 1:45–2:10 | Part 3 ThinkingCap | Chapter card | ASSET | `assets/png/chapter-03-thinkingcap.png` |
| 8 | 2:00–2:30 | "thinks less" | Side-by-side wall of reasoning vs short reasoning (terminal/JSON or two editor panes) | CAPTURE | `raw/C04_reasoning_compare.mp4` |
| 9 | 2:30–2:50 | Results | Wall-time chart, then tokens chart | ASSET | `chart-m4p2-wall.png`, `chart-m4p2-tokens.png` |
| 10 | 2:50–3:15 | Part 4 bmoe | Chapter card | ASSET | `chapter-04-bmoe.png` |
| 11 | 3:05–3:30 | GitHub detour | Browser scroll of issues #972, #974, #936 | CAPTURE | `raw/C05_github_issues.mp4` |
| 12 | 3:30–4:05 | v0.61.0 result | v0.61.0 checklist card | ASSET | `card-v061.png` |
| 13 | 3:50–4:15 | Probe numbers | `plan_noenv.txt` plan lines in terminal (`grep -a '^plan:'`) | CAPTURE | `raw/C06_plan_lines.mp4` |
| 14 | 4:15–4:40 | On paper GPU faster | GPU bandwidth chart | ASSET | `chart-gpu-bw.png` |
| 15 | 4:40–5:10 | Part 5 NPU | Chapter card + simple diagram animation (can be made in editor: big box "35B on CPU", small box "1.2B on NPU", 3 question cards) | ASSET + MOTION | `chapter-05-npu.png` |
| 16 | 5:10–5:50 | The win | Plugin log scrolling: `tail -f /tmp/opencode/npu-decision-assist.log` during a tiny run (or real log file) | CAPTURE | `raw/C07_plugin_log.mp4` |
| 17 | 5:20–5:50 | Numbers | Wall chart (highlight 3rd bar), then time-split chart | ASSET | `chart-m4p2-wall.png`, `chart-time-split.png` |
| 18 | 5:50–6:10 | Part 6 tests | Chapter card | ASSET | `chapter-06-tests.png` |
| 19 | 6:10–6:35 | Ablation | Ablation chart | ASSET | `chart-ablation.png` |
| 20 | 6:35–6:55 | Stack aborted | Show aborted session stats / report snippet (terminal or GitHub) | CAPTURE | `raw/C08_stack_abort.mp4` |
| 21 | 6:55–7:15 | Variance + gate | Variance chart | ASSET | `chart-variance.png` |
| 22 | 7:15–7:35 | Trap test | Bugfix chart | ASSET | `chart-bugfix.png` |
| 23 | 7:35–7:40 | Glimmer | Optional: Glimmer monitor log with `0 edits` highlighted | CAPTURE | `raw/C09_glimmer_abort.mp4` |
| 24 | 7:40–8:20 | Part 7 scoreboard | Chapter card, then scoreboard chart | ASSET | `chapter-07-scoreboard.png`, `chart-scoreboard.png` |
| 25 | 8:05–8:20 | Plugin shipped | Editor showing `scripts/opencode-plugins/npu-assist/index.ts` + `opencode.jsonc` plugin line | CAPTURE | `raw/C10_plugin_code.mp4` |
| 26 | 8:20–9:05 | Part 8 next | Chapter card, next card, GitHub #936 open badge | ASSET + CAPTURE | `chapter-08-next.png`, `card-next.png` |
| 27 | 9:05–9:20 | Close | End card | ASSET | `end-card.png` |

---

## Exact terminal commands for captures

Run from `/home/fabien/llmnpu` (WSL) unless noted. Type them slowly or paste; a big font is better than fast typing.

### C01 — tokens streaming
```bash
cd /home/fabien/llmnpu
# show the task prompt, then the report summary
bat benchmarks/nemochonk_local_2026-12-29/prompt_m4p2_qwen4.txt | head -40
python3 benchmarks/nemochonk_local_2026-12-29/session_stats.py <session-id> | head -40
```
Or simply `less benchmarks/nemochonk_local_2026-12-29/qwen4/session.log` and use an editor/terminal timelapse later in the edit. For a live streaming shot, start a small real run (needs CPU lane, ~1–2 min) — see C07.

### C03 — Strata page
Open the supported-platforms page from the earlier research (x86_64 CUDA/HIP and DGX Spark only), scroll slowly to the requirements section, hover the missing Windows/Linux ARM64 entries.

### C05 — GitHub issues
Open in a browser (logged-out or logged-in, either is fine):
- https://github.com/Helldez/BigMoeOnEdge/issues/972
- https://github.com/Helldez/BigMoeOnEdge/issues/974
- https://github.com/Helldez/BigMoeOnEdge/issues/936
Scroll #972 to our root-cause comment and Helldez's follow-up; scroll #936 to show "Open · 0 comments".

### C06 — v0.61.0 plan lines
```bash
cd /home/fabien/llmnpu/benchmarks/bmoe_v061_2026-12-30
grep -a -E "^plan: device|^plan:   prefill-device|^plan:   devices|^plan:   cache-mb|^plan:   predicted" plan_noenv.txt
```
For the Windows-native shot, open PowerShell on Windows and run:
```powershell
cd C:\Users\fabie\BigMoeOnEdge\bmoe-cli-v0.61.0-windows-arm64
.\bmoe-cli.exe -m "C:\Users\fabie\llmnpu\models\NemoChonk-Nano-95B-A7B-Preview-UD-Q2_K_XL.gguf" --plan-only
```
(record ~10 s of the probe lines scrolling; the full run takes ~30–60 s).

### C07 — plugin log (needs CPU lane)
Start the lane, then record a tiny opencode run in a scratch folder:
```bash
curl -s -X POST -H 'X-LLMNPU: 1' 'http://localhost:8188/api/cpu/start?model=Qwen4-35B-A3B-Q4_K_M-00001-of-00003.gguf&ctx=262144'
# wait for lane health on 8082
mkdir -p /tmp/opencode/yt-demo && cd /tmp/opencode/yt-demo
rm -f /tmp/opencode/npu-decision-assist.log
# in pane 1:
tail -f /tmp/opencode/npu-decision-assist.log
# in pane 2:
opencode run -m unsloth/Qwen4-35B-A3B --agent build --auto "List the files here with the shell tool, then reply DONE."
```
Stop the lane afterwards:
```bash
curl -s -X POST -H 'X-LLMNPU: 1' 'http://localhost:8188/api/cpu/stop'
```

### C08 — stack abort evidence
```bash
cd /home/fabien/llmnpu/benchmarks/nemochonk_local_2026-12-30
python3 - <<'EOF'
import json
d = json.load(open("bc_session_stats_aborted.json"))
print("wall:", round(d["session"]["wall_seconds"]), "s")
print("output tokens:", d["session"]["tokens_output"])
print("turns:", d["session"]["messages"].get("assistant"))
EOF
```
Or show the "Stack test" section of `REPORT.md` in the editor.

### C09 — Glimmer abort
```bash
cd /home/fabien/llmnpu/benchmarks/nemochonk_local_2026-12-30
python3 - <<'EOF'
import json
d = json.load(open("glimmer_c_session_stats_aborted.json"))
print("wall:", round(d["session"]["wall_seconds"]), "s  turns:", d["session"]["messages"].get("assistant"))
print("output tokens:", d["session"]["tokens_output"])
EOF
```
(Highlight on screen: 73 min · 0 edits.)

### C10 — plugin code
Open `scripts/opencode-plugins/npu-assist/index.ts` and `~/.config/opencode/opencode.jsonc` in your editor, scroll the `MODELS`, gate and stats-only sections. Optional: show `git log --oneline -5` with the commits `6e61dc9`, `0573487`, `44a60d2`, `300073d`, `0f789e5`.

---

## B-roll / motion ideas (optional, can be done in CapCut/DaVinci without extra footage)

- **NPU coach diagram** (scene 15): two rounded boxes; animate three chips flying from the small box to the big box — `keep going?`, `finished?`, `how sure?`.
- **Bars growing** (scenes 9, 17, 19, 21, 22): keyframe the chart bars from 0 to final value (or just cross-dissolve between the static charts).
- **Callout zooms** on key numbers: `153 min`, `79 min`, `−49%`, `−64%`, `205 GiB/s`, `#936`.
- **Strikethrough animation** on "Stacking the two: no".

## Audio

- Voice: record yourself or generate TTS from `voiceover.txt` (local Kokoro/Piper = free; ElevenLabs = best quality).
- Music: low ambient bed at −22 to −26 LUFS under voice; duck 3–4 dB when VO speaks. No lyrics.
- SFX: subtle whoosh on chapter cards, soft tick on bar reveals, none on the serious caveat lines.
- Loudness target: −14 LUFS integrated, true peak −1 dBTP (YouTube standard).

## Captions / chapters

- Auto-caption with Whisper/faster-whisper after the final audio is locked; fix `Qwen4`, `ThinkingCap`, `BigMoeOnEdge`, `NemoChonk`, `Adreno`, `X2-90`, `Hexagon`, `GiB/s`, `#936`, `#972`, `#974`.
- Chapter timestamps are in `youtube-metadata.md`; adjust ±2 s to the final cut.
