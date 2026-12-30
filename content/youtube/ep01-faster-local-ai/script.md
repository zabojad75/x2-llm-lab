# EP. 01 — "We made a laptop AI twice as fast"

**Channel:** X2 LLM Lab · **Topic:** Snapdragon X2 Elite Extreme, local AI, no NVIDIA
**Target runtime:** 8:50–9:20 · **Format:** faceless explainer (screen capture + data cards + voiceover)
**Voice:** plain, calm, first-person plural ("we tested", "it didn't work")
**Assets:** all cards/charts live in `assets/png/` (SVG in `assets/svg/`, regenerate with `scripts/package.json` → `npm run assets`)

> **Rule for this channel:** every claim on screen is backed by a log or a file in the repo. Where a number is n=1, say so on screen.
>
> **Actual cut timings:** the timestamps in this script are shooting estimates. The TTS draft (`audio/vo_ep01_michael.mp3`, 8:57) and its 33-slide cut list (`draft/cues_michael.json`) are the reference for the final edit; chapter timestamps in `youtube-metadata.md` match the draft.

---

## 0:00 — Cold open

**VISUAL:** `assets/png/title-card.png` fades in, hold 2 s. Then cut to a screen recording of a terminal streaming tokens (or a timelapse of `session.log` scrolling). Overlay the title card again at the end of the line.

**VO:**
Imagine asking your laptop to build a real coding project — not a toy, a full multi-file job. And it sits there for two and a half hours and burns two hundred thousand tokens doing it.

That is what happened on my Snapdragon laptop. No NVIDIA card. No cloud. Everything running on-device.

Today: how we cut that time almost in half, what failed along the way, and the surprise part of the laptop that turned out to be the secret weapon.

---

## 0:35 — Part 1: the setup

**VISUAL:** `chapter-01-setup.svg`. Then `card-baseline.png`. Optional b-roll: close-up of the laptop / Task Manager showing 48 GB shared memory (no GPU).

**VO:**
The machine is a Snapdragon X2 Elite Extreme: an ARM processor, 48 gigabytes of shared memory, and an Adreno X2-90 graphics chip. It is a phone-style chip scaled up to laptop size.

The model is Qwen4-35B. It is a mixture-of-experts model: 35 billion parameters in the file, but only about 3 billion wake up for each word. That is why it can run locally at all.

Our benchmark task is called M4p2 — a realistic coding job. On the untouched setup it took:

- 153 minutes of wall time.
- 198,000 output tokens.
- 133 assistant turns and 172 tool calls.
- And one compaction: the context filled up, so the model summarized everything and started over.

Two rules for every experiment. One: keep the machine quiet, no other apps burning CPU. Two: never let it get worse just to make it faster. Same quality, or it does not count.

---

## 1:20 — Part 2: the obvious answer didn't work

**VISUAL:** `chapter-02-deadend.svg`. Show a web page / screenshot of the GPU-cache software (Strata) and its supported-platforms page. Maybe a red "no ARM build" stamp animated in the edit.

**VO:**
First instinct: there is software that puts the model's expert layers in the GPU cache to speed things up. Sounds perfect.

Except — no ARM build. It only ships for x86 and big workstation cards. Our laptop cannot run it. Dead end. Move on.

That is down number one.

---

## 1:45 — Part 3: win number one — make it think less

**VISUAL:** `chapter-03-thinkingcap.svg`. Split-screen of two model outputs: the stock model writing a wall of reasoning vs ThinkingCap writing a short one (blur/scale the text so it reads as "long vs short"). Then `chart-m4p2-wall.png` and `chart-m4p2-tokens.png`.

**VO:**
There is a reason the model was slow: it writes a huge amount of thinking before every answer. Thousands of words of reasoning, every turn.

We found a community fine-tune called ThinkingCap. Same base model, trained to reason more briefly.

On the same task:

- Time went from 153 minutes to 90 minutes — down 42 percent.
- Output tokens dropped 47 percent.
- Reasoning text dropped 57 percent.
- Compactions went from one to zero.
- Quality? Identical. The tests passed, the build was clean, and it solved the task in 106 turns.

That is a real win already. Same answer quality, half the chatter.

One small side bonus: we also rigged up a multi-token-prediction head — a small piece that lets the model guess its next words faster. It gave a modest boost. Getting that piece out of the big model file was fragile at first: the file has to start at exactly the right byte alignment. One misalignment and the model decodes garbage. We fixed it, the extracted piece is byte-for-byte identical, and 72 percent of its guesses are accepted. Not bad for a bonus feature.

---

## 2:50 — Part 4: the GPU detour — promising, then blocked

**VISUAL:** `chapter-04-bmoe.svg`. Screen capture of the GitHub issue threads (Helldez/BigMoeOnEdge #972, #974, #936). Cut to `card-v061.png` and `chart-gpu-bw.png`. Brief terminal shot of `plan_noenv.txt` lines.

**VO:**
There is a second model we use: NemoChonk-95B — huge, 95 billion parameters. It is slow for a different reason. Before it can say a word, it has to read your entire prompt first. That step is called prefill, and on this laptop it is painfully slow: about 30 tokens a second, instead of 80.

A community project called BigMoeOnEdge lets a small slice of the model stream from disk onto the GPU. That should fix prefill. On paper, the GPU is much faster: 205 gigabytes a second versus 115 for the CPU. Almost twice as fast.

We tried it, and it crashed instantly. The OpenCL layer of the graphics driver died in the middle of startup.

So we dug through the source code, found the exact line, and reported it upstream on GitHub with a workaround. A few days later the developer shipped a pre-release with the fix. We downloaded it and tested it on the real hardware.

The result: no crash, no workaround flags, and the GPU probes cleanly at that 205 gigabytes a second. The planner even refuses the broken setup up front, with the reason, instead of failing later.

So... win? Partly.

Because it still does not turn on GPU prefill. The last blocker is technical: to stream prefill one expert at a time, the GPU's memory layout has to allow writing a single expert. It does not yet. That issue is still open, with no fix in a release.

So NemoChonk's slow prefill stays slow — for now. Good bug hunting, no speedup yet.

---

## 4:40 — Part 5: the surprise — use the NPU as a coach

**VISUAL:** `chapter-05-npu.svg`. Simple animated diagram: a big box "35B model on CPU" with a small box "1.2B coach on NPU" passing three little question cards: "keep going?", "finished?", "how sure?". Then `chart-m4p2-wall.png` (highlight the third bar) and `chart-time-split.png`.

**VO:**
Here is the pivot.

The laptop has a third chip that nobody was using: the NPU. A tiny AI accelerator built for small, fast AI.

What if, instead of making the big model faster, we gave it a coach?

We put a tiny 1.2-billion-parameter model on the NPU. After every step, the coach gets a short summary and answers three questions:

1. Should we keep going?
2. Are we finished?
3. How confident am I?

Then we feed that back to the big model as a short, neutral note.

The coach does not code. It does not think. It just keeps the big model on track.

On the stock Qwen4 — no fine-tune, just the coach:

- Time went from 153 minutes to 79 minutes — down 49 percent.
- Output tokens dropped 64 percent.
- Turns went from 133 to 55.
- Quality: identical.

That is a bigger win than the fine-tune. And it cost almost nothing: 53 quick NPU calls, 13 seconds in total across an hour-long run.

---

## 5:50 — Part 6: testing it honestly

**VISUAL:** `chapter-06-tests.svg`. `chart-ablation.png`, then `chart-scoreboard.png` later. Screen shots of the aborted log lines for the stack test, the plugin log for the gate, `chart-variance.png`, `chart-bugfix.png`.

**VO:**
It sounds too good, so we poked at it.

First, an ablation: what actually helps? If we just insert a generic "stay focused" note, without calling the NPU, tokens drop 18 percent. With the NPU's real numbers, they drop 40 percent. So the statistics do the work.

Second, stacking both wins: ThinkingCap plus the coach. Result — worse. The NPU gave mixed signals, like "revise" and "backtrack", and ThinkingCap started second-guessing itself. It burned 16,000 tokens in a single turn and hit the cap. We aborted it. Lesson: do not stack.

So we built the refined plugin: clean stats only, and only inject a note when the coach is confident — over 60 percent. We ran it again. The second run saved 28 percent of tokens instead of 40. The direction holds, the size varies. We say that on screen, honestly, n equals one.

Third, a trap test: a small bug-fix task where the visible test passes with the wrong answer, and a hidden check catches sloppy work. Both with and without the coach got it right — no premature "done". But on a tiny 80-second task, the coach made it take 157 seconds. Overhead. It is a tool for long tasks, not short ones.

Fourth, we tried another model, Glimmer, with the same coach. It stopped freezing, which was progress — but after 73 minutes it still had not edited a single file. Too slow. Shelved until someone tries lower reasoning effort.

---

## 7:40 — Part 7: where we landed

**VISUAL:** `chapter-07-scoreboard.svg`, then `chart-scoreboard.png`. Show the committed plugin file path on screen and the config entry.

**VO:**
The coach is now a plugin — committed, in the global config, enabled for Qwen4. When the CPU server is off, the machine stays quiet. The laptop can still run local coding sessions.

The scoreboard:

- ThinkingCap: down 42 percent time, same quality. Keep.
- NPU coach on stock Qwen4: down 49 percent time and 64 percent tokens, same quality. Keep.
- Stacking the two: no.
- BigMoeOnEdge v0.61.0: bugs fixed and verified — GPU prefill still waiting on one upstream issue.
- Glimmer: not ready.

---

## 8:20 — Part 8: what's next

**VISUAL:** `chapter-08-next.svg`, `card-next.png`. Show the open GitHub issue #936 and a simple "waiting" badge.

**VO:**
Three things to watch.

One: when that last BigMoeOnEdge issue gets fixed, retry GPU prefill for NemoChonk. The GPU measured almost twice the CPU's speed, so expect a meaningful prefill boost.

Two: try the gated coach with ThinkingCap. The earlier stack test used the old, noisier version.

Three: Glimmer with lower reasoning effort, if anyone wants a 30B-class alternative.

---

## 9:05 — Close

**VISUAL:** `end-card.png`. Background: laptop on a desk / final shot of the task completed. End screen with subscribe button and next video.

**VO:**
The big lesson was not "buy better hardware."

We got our biggest speedup not by making the big model faster, but by making it think less — and letting a tiny model on an unused chip be its coach.

Same quality. Half the time. On a laptop.

If you want the full write-up, the GitHub issue links and the plugin are in the description. See you in the next one.

---

## Fact-check appendix (for the description / pinned comment)

- Baseline M4p2 (stock Qwen4-35B-A3B, CPU lane, ctx 262144): 153 min 21 s, 197,956 out, 133 turns, 172 tools, 1 compaction (~12 min) — `benchmarks/nemochonk_local_2026-12-29/qwen4/`.
- ThinkingCap Q4_K_M + MTP sidecar: 89 min 34 s (−41.6 %), 104,048 out (−47.4 %), 106 turns, 140 tools, reasoning −56.6 %, 0 compactions, same validated quality — `benchmarks/nemochonk_local_2026-12-30/`.
- Qwen4 + NPU coach (LiquidAI d1-2B Q4_0 on Hexagon NPU, 3 choice questions, 53 injections / 13.2 s): 78 min 37 s (−48.7 %), 71,488 out (−63.9 %), 55 turns, 82 tools, reasoning −62.6 %, 0 compactions, same quality.
- Ablation (smoke C1): baseline 41,659 out; guidance-only 34,181 (−18 %); stats-only 25,104 (−40 %); both 24,861 (−40 %). All PASS oracle.
- Variance repeat (gated stats-only): 30,074 out (−28 %) / 1,359 s — second sample vs first −40 % / 915 s.
- Stack test (ThinkingCap + "both" plugin): aborted at 45 min after a 16K-token turn and mixed NPU stats.
- Bugfix trap probe: baseline 82 s / 2,320 out, assist 157 s / 3,713 out; both 6/6 hidden oracle.
- bmoe v0.61.0 on Adreno X2-90, no OpenCL env vars: GPUOpenCL probe passes (39 GiB/s one token, 205 wide, experts 35.4, dense 79.4); CPU 27/115; Vulkan UNUSABLE without bf16 env; `prefill-device off` with arena reason, `devices cpu only`; with `GGML_VK_DISABLE_BF16_NATIVE=1`: Vulkan 47/58, GPUOpenCL 40/205, still `prefill-device off`.
- bmoe #974 merged/closed; #936 open (single-expert write into OpenCL re-laid tensor).
