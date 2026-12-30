#!/usr/bin/env python3
"""Generate SVG graphics for the X2 Lab YouTube channel (ep.01 + channel branding).

All numbers are taken from:
  benchmarks/nemochonk_local_2026-12-30/REPORT.md
  benchmarks/nemochonk_local_2026-12-29/qwen4/REPORT.md
  benchmarks/bmoe_v061_2026-12-30/plan_noenv.txt
Edit the DATA dicts below if a number changes, rerun, then run svg_to_png.mjs.
"""
from __future__ import annotations

import html
from pathlib import Path

BASE = Path(__file__).resolve().parents[1]
EP = BASE / "ep01-faster-local-ai" / "assets" / "svg"
CH = BASE / "channel" / "assets" / "svg"

BG1, BG2 = "#070b14", "#0e1524"
PANEL = "#121c31"
STROKE = "#22304d"
TEXT = "#f1f5f9"
MUTED = "#94a3b8"
DIM = "#64748b"
CYAN = "#22d3ee"
LIME = "#a3e635"
AMBER = "#fbbf24"
RED = "#f87171"
BLUE = "#60a5fa"
SANS = "DejaVu Sans"
MONO = "DejaVu Sans Mono"


def esc(s: str) -> str:
    return html.escape(str(s), quote=True)


def text(x, y, s, size=36, fill=TEXT, weight="normal", anchor="start", mono=False,
         opacity=1.0, extra=""):
    fam = MONO if mono else SANS
    return (f'<text x="{x}" y="{y}" font-family="{fam}" font-size="{size}" '
            f'font-weight="{weight}" fill="{fill}" text-anchor="{anchor}" '
            f'opacity="{opacity}" {extra}>{esc(s)}</text>')


def rect(x, y, w, h, fill=PANEL, rx=0, stroke="none", sw=0, opacity=1.0):
    return (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{fill}" '
            f'rx="{rx}" stroke="{stroke}" stroke-width="{sw}" opacity="{opacity}"/>')


def base(w, h):
    defs = f'''<defs>
<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
  <stop offset="0" stop-color="{BG1}"/><stop offset="1" stop-color="{BG2}"/>
</linearGradient>
<radialGradient id="glow" cx="0.85" cy="0.1" r="0.7">
  <stop offset="0" stop-color="{CYAN}" stop-opacity="0.16"/>
  <stop offset="1" stop-color="{CYAN}" stop-opacity="0"/>
</radialGradient>
<radialGradient id="glow2" cx="0.05" cy="1.0" r="0.6">
  <stop offset="0" stop-color="{LIME}" stop-opacity="0.08"/>
  <stop offset="1" stop-color="{LIME}" stop-opacity="0"/>
</radialGradient>
</defs>'''
    out = [defs, f'<rect width="{w}" height="{h}" fill="url(#bg)"/>',
           f'<rect width="{w}" height="{h}" fill="url(#glow)"/>',
           f'<rect width="{w}" height="{h}" fill="url(#glow2)"/>']
    # subtle dot grid
    step = 80
    dots = []
    for gx in range(40, w, step):
        for gy in range(40, h, step):
            dots.append(f'M{gx},{gy}h0.01')
    out.append(f'<path d="{" ".join(dots)}" stroke="{STROKE}" stroke-width="2" '
               f'stroke-linecap="round" opacity="0.45"/>')
    # top accent line
    out.append(f'<rect x="0" y="0" width="{w}" height="6" fill="{CYAN}" opacity="0.65"/>')
    return out


def footer(w, h, source, brand="X2 LLM LAB"):
    return [
        f'<line x1="80" y1="{h-72}" x2="{w-80}" y2="{h-72}" stroke="{STROKE}" stroke-width="2"/>',
        text(80, h - 32, source, 22, DIM),
        text(w - 80, h - 32, brand, 26, MUTED, "bold", anchor="end"),
    ]


def header(w, kicker, title, subtitle=None, title_size=72):
    out = [
        text(80, 112, kicker.upper(), 28, CYAN, "bold", extra='letter-spacing="4"'),
        text(80, 112 + title_size + 22, title, title_size, TEXT, "bold"),
    ]
    if subtitle:
        out.append(text(80, 112 + title_size + 78, subtitle, 30, MUTED))
    return out


def svg(w, h, parts):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
            f'viewBox="0 0 {w} {h}">\n' + "\n".join(parts) + "\n</svg>\n")


def save(path: Path, content: str):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content)


# ---------------------------------------------------------------- chart helpers

def bar_chart(fname, kicker, title, subtitle, rows, source, *,
              max_val=None, fmt=lambda v: f"{v:g}", unit="", w=1920, h=1080,
              bar_colors=None, highlight=None, note=None):
    """rows: list of dicts {label, sub, value, delta, color}"""
    parts = base(w, h)
    parts += header(w, kicker, title, subtitle, title_size=68)
    n = len(rows)
    plot_top = 390
    plot_bot = 930 if note else 960
    row_h = (plot_bot - plot_top) / n
    bar_h = min(84, row_h * 0.48)
    x0 = 540
    max_w = 1010
    mv = max_val or max(r["value"] for r in rows)
    # baseline axes
    parts.append(f'<line x1="{x0}" y1="{plot_top-10}" x2="{x0}" y2="{plot_bot-10}" stroke="{STROKE}" stroke-width="2"/>')
    for r_i, r in enumerate(rows):
        cy = plot_top + row_h * r_i + row_h / 2
        by = cy - bar_h / 2
        bw = max(6, r["value"] / mv * max_w)
        color = r.get("color") or (bar_colors[r_i] if bar_colors else CYAN)
        parts.append(text(80, cy - 6, r["label"], 38, TEXT, "bold"))
        if r.get("sub"):
            parts.append(text(80, cy + 34, r["sub"], 25, MUTED))
        # track
        parts.append(rect(x0, by, max_w, bar_h, PANEL, rx=14))
        parts.append(rect(x0, by, bw, bar_h, color, rx=14, opacity=1.0 if (highlight is None or r_i == highlight) else 0.75))
        # value + delta
        vx = x0 + bw + 18
        val = fmt(r["value"]) + (f" {unit}" if unit else "")
        delta = r.get("delta")
        if delta:
            parts.append(text(vx, cy + 12, val, 36, TEXT, "bold"))
            # measure approx: 36px font ~0.58 px per char
            vw = len(val) * 20 + 30
            chip_w = max(92, len(delta) * 23 + 28)
            chip_x = vx + vw
            chip_color = LIME if delta.startswith("−") or delta.startswith("-") else RED
            parts.append(rect(chip_x, cy - 25, chip_w, 48, chip_color, rx=24, opacity=0.16))
            parts.append(text(chip_x + chip_w / 2, cy + 9, delta, 27, chip_color, "bold", anchor="middle"))
        else:
            parts.append(text(vx, cy + 12, val, 36, TEXT, "bold"))
    if note:
        parts.append(rect(80, 948, w - 160, 58, PANEL, rx=14, stroke=STROKE, sw=2))
        parts.append(text(104, 985, note, 26, MUTED))
    parts += footer(w, h, source)
    save(EP / fname, svg(w, h, parts))


def chart_time_split():
    w, h = 1920, 1080
    parts = base(w, h)
    parts += header(w, "M4p2 · where the time went",
                    "Decode shrank — prefill became the new cost",
                    "Wall-clock split: generation vs prompt processing vs tools", 64)
    rows = [
        ("Stock Qwen4", "baseline", [(118, "decode", CYAN), (28, "prefill", LIME), (7, "tools", DIM)]),
        ("ThinkingCap", "fine-tune", [(66, "decode", CYAN), (22, "prefill", LIME), (1.4, "tools", DIM)]),
        ("Qwen4 + NPU coach", "coach", [(43, "decode", CYAN), (34, "prefill", LIME), (1.2, "tools", DIM)]),
    ]
    x0, max_w, mv = 560, 1110, 153.4
    top = 430
    row_h = 175
    bh = 88
    for i, (label, total, segs) in enumerate(rows):
        cy = top + i * row_h
        parts.append(text(80, cy + 14, label, 38, TEXT, "bold"))
        parts.append(text(80, cy + 52, total + " active", 25, MUTED))
        cx = x0
        for val, name, color in segs:
            sw = val / mv * max_w
            parts.append(rect(cx, cy - bh / 2, sw, bh, color, rx=10))
            if sw > 90:
                parts.append(text(cx + sw / 2, cy + 10, f"{val:g}m", 30, BG1, "bold", anchor="middle"))
            cx += sw + 3
        parts.append(text(cx + 14, cy + 12, f"{sum(s[0] for s in segs):.0f} min", 32, TEXT, "bold"))
    # legend
    lx = 560
    ly = 965
    for name, color in [("Decode (generation)", CYAN), ("Prefill (prompt processing)", LIME), ("Tools + overhead", DIM)]:
        parts.append(rect(lx, ly - 24, 28, 28, color, rx=6))
        parts.append(text(lx + 40, ly, name, 27, MUTED))
        lx += 40 + len(name) * 16 + 44
    parts += footer(w, h, "Source: benchmarks/nemochonk_local_2026-12-30/REPORT.md · n=1 per arm")
    save(EP / "chart-time-split.svg", svg(w, h, parts))


def chart_variance():
    w, h = 1920, 1080
    parts = base(w, h)
    parts += header(w, "Smoke C1 · variance check",
                    "Direction holds, magnitude varies",
                    "Output tokens, same short task, stats-only coach (n=1 per run)", 64)
    rows = [
        {"label": "Baseline", "sub": "no coach · 1452 s", "value": 41659, "color": DIM},
        {"label": "Stats-only · run 1", "sub": "no gate · 915 s", "value": 25104, "delta": "−40%", "color": CYAN},
        {"label": "Stats-only · run 2", "sub": "gated 0.6 · 1359 s", "value": 30074, "delta": "−28%", "color": CYAN},
        {"label": "Both (original C)", "sub": "guidance + stats · 1053 s", "value": 24861, "delta": "−40%", "color": LIME},
    ]
    max_v = 41659
    x0, max_w = 560, 1010
    top, row_h = 400, 138
    bh = 68
    for i, r in enumerate(rows):
        cy = top + i * row_h + row_h / 2
        bw = r["value"] / max_v * max_w
        parts.append(text(80, cy - 4, r["label"], 35, TEXT, "bold"))
        parts.append(text(80, cy + 32, r["sub"], 24, MUTED))
        parts.append(rect(x0, cy - bh / 2, max_w, bh, PANEL, rx=12))
        parts.append(rect(x0, cy - bh / 2, bw, bh, r["color"], rx=12))
        vx = x0 + bw + 16
        val = f"{r['value']/1000:.1f}K"
        parts.append(text(vx, cy + 10, val, 32, TEXT, "bold"))
        if r.get("delta"):
            parts.append(text(vx + 96, cy + 10, r["delta"], 28, LIME, "bold"))
    parts.append(rect(80, 948, w - 160, 58, PANEL, rx=14, stroke=STROKE, sw=2))
    parts.append(text(104, 985, "Two coach runs: −40% and −28% output tokens. Baseline is n=1 — treat percentages as indicative.", 26, MUTED))
    parts += footer(w, h, "Source: benchmarks/nemochonk_local_2026-12-30/REPORT.md")
    save(EP / "chart-variance.svg", svg(w, h, parts))


def chart_gpu_bw():
    w, h = 1920, 1080
    parts = base(w, h)
    parts += header(w, "BigMoeOnEdge v0.61.0 · Adreno X2-90 probe",
                    "The GPU is ~1.8× faster on paper",
                    "512-token wide probe, effective bandwidth (GiB/s) — measured on this laptop", 64)
    rows = [
        ("CPU (18 cores)", "host baseline", 115, BLUE),
        ("Vulkan0", "needs bf16 env workaround", 58, DIM),
        ("GPUOpenCL", "probe now works, no env vars", 205, LIME),
    ]
    x0, max_w, mv = 540, 1010, 210
    top, row_h, bh = 440, 165, 86
    for i, (label, sub, val, color) in enumerate(rows):
        cy = top + i * row_h
        bw = val / mv * max_w
        parts.append(text(80, cy - 4, label, 38, TEXT, "bold"))
        parts.append(text(80, cy + 32, sub, 24, MUTED))
        parts.append(rect(x0, cy - bh / 2, max_w, bh, PANEL, rx=14))
        parts.append(rect(x0, cy - bh / 2, bw, bh, color, rx=14))
        parts.append(text(x0 + bw + 18, cy + 12, f"{val} GiB/s", 36, TEXT, "bold"))
        if val == 205:
            parts.append(text(x0 + bw - 22, cy + 11, "≈1.8× CPU", 30, BG1, "bold", anchor="end"))
    parts.append(rect(80, 918, w - 160, 76, PANEL, rx=14, stroke=STROKE, sw=2))
    parts.append(text(104, 952, "v0.61.0 fixes confirmed: probe no longer crashes without env vars; planner refuses the bad prefill setup up front.", 25, MUTED))
    parts.append(text(104, 982, "But streamed GPU prefill on NemoChonk is still blocked by #936 (single-expert write into the re-laid tensor).", 25, AMBER))
    parts += footer(w, h, "Source: benchmarks/bmoe_v061_2026-12-30/plan_noenv.txt")
    save(EP / "chart-gpu-bw.svg", svg(w, h, parts))


# ---------------------------------------------------------------- slides/cards

def title_card():
    w, h = 1920, 1080
    parts = base(w, h)
    parts.append(text(110, 230, "SNAPDRAGON X2 ELITE · ON-DEVICE AI · EP. 01", 32, CYAN, "bold", extra='letter-spacing="5"'))
    parts.append(text(110, 430, "We made a laptop AI", 98, TEXT, "bold"))
    parts.append(text(110, 565, "twice as fast", 112, LIME, "bold"))
    parts.append(text(110, 690, "No NVIDIA. No cloud. Same quality.", 46, MUTED))
    # big arrow chip
    parts.append(rect(1380, 320, 440, 290, PANEL, rx=36, stroke=STROKE, sw=3))
    parts.append(text(1420, 430, "2h 33m", 62, MUTED, "bold"))
    parts.append(text(1420, 555, "1h 19m", 88, LIME, "bold"))
    parts.append(text(110, 900, "153 min → 79 min   ·   −49% time   ·   −64% tokens", 42, CYAN, "bold", mono=True))
    parts += footer(w, h, "A Snapdragon X2 Elite Extreme benchmark story")
    save(EP / "title-card.svg", svg(w, h, parts))


def chapter_card(num, title, sub, fname):
    w, h = 1920, 1080
    parts = base(w, h)
    parts.append(text(110, 330, f"PART {num}", 40, CYAN, "bold", extra='letter-spacing="6"'))
    parts.append(text(110, 470, title, 108, TEXT, "bold"))
    parts.append(text(110, 570, sub, 44, MUTED))
    parts.append(rect(110, 660, 220, 8, LIME, rx=4))
    parts.append(text(110, 1010, "X2 LLM LAB", 30, MUTED, "bold", extra='letter-spacing="4"'))
    save(EP / fname, svg(w, h, parts))


def card_baseline():
    w, h = 1920, 1080
    parts = base(w, h)
    parts += header(w, "The baseline · M4p2 coding task", "Before: 2 hours 33 minutes", None, 72)
    stats = [("153 min", "wall clock"), ("198K", "output tokens"),
             ("133", "assistant turns"), ("172", "tool calls"), ("1", "compaction (~12 min)")]
    x = 80
    cw = (w - 160 - 4 * 24) / 5
    for i, (big, small) in enumerate(stats):
        cx = x + i * (cw + 24)
        parts.append(rect(cx, 380, cw, 260, PANEL, rx=24, stroke=STROKE, sw=2))
        parts.append(text(cx + cw / 2, 510, big, 64, RED if i in (0, 4) else TEXT, "bold", anchor="middle"))
        parts.append(text(cx + cw / 2, 580, small, 26, MUTED, anchor="middle"))
    parts.append(rect(80, 700, w - 160, 200, PANEL, rx=24, stroke=STROKE, sw=2))
    parts.append(text(120, 765, "Stock Qwen4-35B-A3B · CPU lane · ctx 262144 · one real coding job", 34, TEXT, "bold"))
    parts.append(text(120, 825, "One compaction: the model filled its context, summarized everything, and started again.", 29, MUTED))
    parts.append(text(120, 875, "Quality bar: tests, clippy, fmt, build clean · hidden oracle 122/127 (5 known panel-tuning rows).", 27, MUTED))
    parts += footer(w, h, "Source: benchmarks/nemochonk_local_2026-12-29/qwen4/")
    save(EP / "card-baseline.svg", svg(w, h, parts))


def card_v061():
    w, h = 1920, 1080
    parts = base(w, h)
    parts += header(w, "GitHub detour · Helldez/BigMoeOnEdge #972/#974",
                    "v0.61.0 tested — both fixes confirmed", None, 66)
    items = [
        (True, "OpenCL probe with NO env vars — no crash", "Previously died with signal -1073740791 / status -30."),
        (True, "Wide probe now 205 GiB/s vs CPU 115 (≈1.8×)", "Up from 143 GiB/s with the old GGML_OPENCL_MOE_GEMM_IQ=0 workaround."),
        (True, "Planner refuses the bad prefill setup up front", "prefill-device off with the reason; devices cpu only."),
        (False, "GPU prefill still off for NemoChonk", "OpenCL's re-laid expert layout can't write one expert at a time — issue #936, still open."),
    ]
    y = 330
    for ok, head, sub in items:
        parts.append(rect(80, y, w - 160, 140, PANEL, rx=20, stroke=STROKE, sw=2))
        badge = LIME if ok else AMBER
        parts.append(rect(110, y + 36, 68, 68, badge, rx=34, opacity=0.16))
        parts.append(text(144, y + 86, "✓" if ok else "✗", 44, badge, "bold", anchor="middle"))
        parts.append(text(210, y + 66, head, 36, TEXT, "bold"))
        parts.append(text(210, y + 108, sub, 26, MUTED))
        y += 160
    parts += footer(w, h, "Tested on Adreno X2-90 · benchmarks/bmoe_v061_2026-12-30/")
    save(EP / "card-v061.svg", svg(w, h, parts))


def chart_scoreboard():
    w, h = 1920, 1080
    parts = base(w, h)
    parts += header(w, "Where we landed", "The scoreboard", None, 72)
    cols = [
        ("KEEP", LIME, [
            ("ThinkingCap fine-tune", "−42% wall · −47% tokens · same quality"),
            ("NPU coach (stock Qwen4)", "−49% wall · −64% tokens · same quality"),
            ("Operational plugin", "stats-only note + confidence gate ≥ 0.6"),
        ]),
        ("DROP / WAIT", AMBER, [
            ("ThinkingCap + coach stack", "made the model argue with itself — aborted"),
            ("Glimmer at xhigh effort", "73 min, 0 edits — needs lower reasoning effort"),
            ("NemoChonk GPU prefill", "waiting on bmoe issue #936"),
        ]),
    ]
    for c_i, (head, color, items) in enumerate(cols):
        cx = 80 + c_i * (w / 2 + 0)
        cw = w / 2 - 110
        parts.append(rect(cx, 320, cw, 610, PANEL, rx=24, stroke=STROKE, sw=2))
        badge_w = max(150, len(head) * 20 + 48)
        parts.append(rect(cx + 30, 350, badge_w, 44, color, rx=22, opacity=0.16))
        parts.append(text(cx + 30 + badge_w / 2, 381, head, 24, color, "bold", anchor="middle", extra='letter-spacing="2"'))
        yy = 450
        for name, desc in items:
            parts.append(text(cx + 30, yy, name, 34, TEXT, "bold"))
            parts.append(text(cx + 30, yy + 42, desc, 25, MUTED))
            yy += 150
    parts += footer(w, h, "Source: benchmarks/nemochonk_local_2026-12-30/REPORT.md · n=1 per arm on M4p2")
    save(EP / "chart-scoreboard.svg", svg(w, h, parts))


def card_next():
    w, h = 1920, 1080
    parts = base(w, h)
    parts += header(w, "What's next", "Three things to watch", None, 72)
    items = [
        ("1", "bmoe #936 lands → retry GPU prefill on NemoChonk",
         "Probed GPUOpenCL is ~1.8× host wide → expect ~1.3–1.7× net prefill, CPU decode unchanged."),
        ("2", "Gated coach + ThinkingCap",
         "The old stack test used the noisy 'both' plugin; the stats-only gated version is untested on it."),
        ("3", "Glimmer at lower reasoning effort",
         "The coach broke the freeze, but xhigh is still too slow; retry lower effort, then widen MODELS."),
    ]
    y = 330
    for num, head, sub in items:
        parts.append(rect(80, y, w - 160, 150, PANEL, rx=22, stroke=STROKE, sw=2))
        parts.append(rect(110, y + 35, 80, 80, CYAN, rx=20, opacity=0.16))
        parts.append(text(150, y + 90, num, 46, CYAN, "bold", anchor="middle"))
        parts.append(text(220, y + 68, head, 37, TEXT, "bold"))
        parts.append(text(220, y + 114, sub, 26, MUTED))
        y += 172
    parts += footer(w, h, "Follow the repo: Helldez/BigMoeOnEdge #972 · #936")
    save(EP / "card-next.svg", svg(w, h, parts))


def end_card():
    w, h = 1920, 1080
    parts = base(w, h)
    parts.append(text(960, 380, "X2 LLM LAB", 126, TEXT, "bold", anchor="middle", extra='letter-spacing="8"'))
    parts.append(rect(730, 425, 460, 8, LIME, rx=4))
    parts.append(text(960, 520, "Local AI on Snapdragon X2 Elite", 46, CYAN, "bold", anchor="middle"))
    parts.append(text(960, 600, "Benchmarks · hacks · honest numbers", 34, MUTED, anchor="middle"))
    parts.append(text(960, 760, "Full write-up & links in the description", 32, MUTED, anchor="middle"))
    parts.append(text(960, 820, "Next: can the NPU make a 95B model usable?", 36, LIME, "bold", anchor="middle"))
    parts += footer(w, h, "Thanks for watching")
    save(EP / "end-card.svg", svg(w, h, parts))


def thumbs():
    w, h = 1280, 720

    # Thumbnail A — direct ask: "Faster Qwen using the NPU"
    parts = base(w, h)
    parts.append(f'<rect x="0" y="0" width="{w}" height="{h}" fill="#070b14" opacity="0.55"/>')
    parts.append(text(56, 92, "SNAPDRAGON X2 ELITE · NO NVIDIA", 34, CYAN, "bold", extra='letter-spacing="2"'))
    parts.append(text(56, 260, "FASTER QWEN", 136, TEXT, "bold"))
    parts.append(text(56, 400, "USING THE NPU", 112, LIME, "bold"))
    parts.append(text(56, 505, "−49% wall time · same quality", 46, TEXT, "bold"))
    parts.append(text(56, 650, "Snapdragon X2 Elite Extreme", 36, MUTED))
    # badge bottom-right
    parts.append(rect(1010, 462, 210, 190, PANEL, rx=28, stroke=LIME, sw=6))
    parts.append(text(1115, 558, "−49%", 62, LIME, "bold", anchor="middle"))
    parts.append(text(1115, 617, "WALL TIME", 23, MUTED, "bold", anchor="middle"))
    save(EP / "thumb-a.svg", svg(w, h, parts))

    # Thumbnail B — the number story with chip motif
    parts = base(w, h)
    parts.append(f'<rect x="0" y="0" width="{w}" height="{h}" fill="#070b14" opacity="0.55"/>')
    parts.append(text(64, 108, "LOCAL 35B AI · NO NVIDIA", 38, CYAN, "bold", extra='letter-spacing="3"'))
    parts.append(text(64, 275, "2.5h", 155, TEXT, "bold"))
    parts.append(text(64, 435, "→ 1h 19m", 126, LIME, "bold"))
    parts.append(text(64, 548, "SAME QUALITY ✓", 56, TEXT, "bold"))
    parts.append(text(64, 640, "Snapdragon X2 Elite Extreme", 40, MUTED))
    parts.append('<g opacity="0.9">')
    parts.append(rect(950, 190, 260, 260, PANEL, rx=34, stroke=CYAN, sw=6))
    parts.append(rect(1005, 245, 150, 150, "#0b1220", rx=22, stroke=STROKE, sw=4))
    parts.append(text(1080, 343, "X2", 74, CYAN, "bold", anchor="middle", mono=True))
    for i in range(4):
        p = 250 + i * 48
        parts.append(f'<rect x="920" y="{p}" width="30" height="12" fill="{CYAN}" opacity="0.7"/>')
        parts.append(f'<rect x="1210" y="{p}" width="30" height="12" fill="{CYAN}" opacity="0.7"/>')
        parts.append(f'<rect x="{970 + i * 52}" y="160" width="12" height="30" fill="{CYAN}" opacity="0.7"/>')
        parts.append(f'<rect x="{970 + i * 52}" y="450" width="12" height="30" fill="{CYAN}" opacity="0.7"/>')
    parts.append('</g>')
    save(EP / "thumb-b.svg", svg(w, h, parts))

    # Thumbnail C — curiosity variant
    parts = base(w, h)
    parts.append(f'<rect x="0" y="0" width="{w}" height="{h}" fill="#070b14" opacity="0.55"/>')
    parts.append(text(56, 96, "LOCAL 35B AI · NO NVIDIA", 36, CYAN, "bold", extra='letter-spacing="3"'))
    parts.append(text(56, 255, "THE NPU MADE", 104, TEXT, "bold"))
    parts.append(text(56, 395, "QWEN 2× FASTER", 112, LIME, "bold"))
    parts.append(text(56, 505, "2.5h → 1h 19m · same quality", 46, TEXT, "bold"))
    parts.append(text(56, 630, "A tiny 1.2B coach on the Hexagon NPU", 34, MUTED))
    save(EP / "thumb-c.svg", svg(w, h, parts))


def channel_assets():
    # Avatar 800x800 (keep content inside central circle)
    w, h = 800, 800
    defs = f'''<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
<stop offset="0" stop-color="{BG1}"/><stop offset="1" stop-color="{BG2}"/></linearGradient></defs>'''
    parts = [defs, f'<rect width="{w}" height="{h}" fill="url(#bg)"/>',
             f'<circle cx="400" cy="400" r="330" fill="none" stroke="{CYAN}" stroke-width="10" opacity="0.35"/>']
    parts.append(text(400, 420, "X2", 210, CYAN, "bold", anchor="middle", mono=True))
    parts.append(rect(250, 480, 300, 10, LIME, rx=5))
    parts.append(text(400, 585, "LLM LAB", 84, TEXT, "bold", anchor="middle", extra='letter-spacing="4"'))
    save(CH / "avatar.svg", svg(w, h, parts))

    # Banner 2560x1440 (safe area centre 1546x423)
    w, h = 2560, 1440
    parts = base(w, h)
    for cx in (330, 2230):
        parts.append(rect(cx - 150, 570, 300, 300, "none", rx=40, stroke=STROKE, sw=6, opacity=0.8))
        parts.append(text(cx, 760, "X2", 120, STROKE, "bold", anchor="middle", mono=True))
    parts.append(text(1280, 660, "X2 LLM LAB", 168, TEXT, "bold", anchor="middle", extra='letter-spacing="10"'))
    parts.append(rect(1050, 710, 460, 10, LIME, rx=5))
    parts.append(text(1280, 810, "Local AI on Snapdragon X2 Elite", 62, CYAN, "bold", anchor="middle"))
    parts.append(text(1280, 890, "Benchmarks · hacks · honest numbers", 44, MUTED, anchor="middle"))
    save(CH / "banner.svg", svg(w, h, parts))


def main():
    # Title + chapters
    title_card()
    chapters = [
        ("01", "A 35B model on a laptop", "One real coding task, two and a half hours", "chapter-01-setup.svg"),
        ("02", "The obvious answer", "Fancy GPU cache software… wrong chip", "chapter-02-deadend.svg"),
        ("03", "Win #1: think less", "The ThinkingCap fine-tune", "chapter-03-thinkingcap.svg"),
        ("04", "The GPU detour", "BigMoeOnEdge: bugs fixed, still blocked", "chapter-04-bmoe.svg"),
        ("05", "The surprise", "The idle NPU becomes the coach", "chapter-05-npu.svg"),
        ("06", "Testing it honestly", "Ablation · stacking · variance · a trap", "chapter-06-tests.svg"),
        ("07", "Where we landed", "The scoreboard", "chapter-07-scoreboard.svg"),
        ("08", "What's next", "One upstream fix, three experiments", "chapter-08-next.svg"),
    ]
    for num, t, s, fn in chapters:
        chapter_card(num, t, s, fn)

    # Data charts
    bar_chart(
        "chart-m4p2-wall.svg", "M4p2 · wall time",
        "Same task, same day, three setups",
        "A 2.5-hour coding job on one laptop — lower is better",
        [
            {"label": "Stock Qwen4", "sub": "baseline", "value": 153.4, "color": DIM},
            {"label": "ThinkingCap", "sub": "shorter-reasoning fine-tune", "value": 89.6, "delta": "−42%", "color": CYAN},
            {"label": "Qwen4 + NPU coach", "sub": "tiny model on the NPU", "value": 78.6, "delta": "−49%", "color": LIME},
        ],
        "Source: benchmarks/nemochonk_local_2026-12-30/REPORT.md · n=1 per arm",
        fmt=lambda v: f"{v:.1f}", unit="min", highlight=2)

    bar_chart(
        "chart-m4p2-tokens.svg", "M4p2 · output tokens",
        "The model wrote less — not worse",
        "Output tokens over the whole session (lower is better)",
        [
            {"label": "Stock Qwen4", "sub": "baseline", "value": 198, "color": DIM},
            {"label": "ThinkingCap", "sub": "reasoning text −57%", "value": 104, "delta": "−47%", "color": CYAN},
            {"label": "Qwen4 + NPU coach", "sub": "turns 133 → 55", "value": 71.5, "delta": "−64%", "color": LIME},
        ],
        "Source: benchmarks/nemochonk_local_2026-12-30/REPORT.md · quality validated equal on all three",
        fmt=lambda v: f"{v:g}", unit="K", highlight=2)

    bar_chart(
        "chart-m4p2-turns.svg", "M4p2 · turns & tool calls",
        "Half the turns, half the tool calls",
        "Assistant turns and tool calls in the same session",
        [
            {"label": "Stock Qwen4", "sub": "133 turns · 172 tools", "value": 133, "color": DIM},
            {"label": "ThinkingCap", "sub": "106 turns · 140 tools", "value": 106, "delta": "−20%", "color": CYAN},
            {"label": "Qwen4 + NPU coach", "sub": "55 turns · 82 tools", "value": 55, "delta": "−59%", "color": LIME},
        ],
        "Source: benchmarks/nemochonk_local_2026-12-30/REPORT.md",
        fmt=lambda v: f"{v:g}", unit="turns", highlight=2)

    chart_time_split()

    bar_chart(
        "chart-ablation.svg", "Smoke C1 · ablation",
        "It's the NPU numbers, not the pep talk",
        "Output tokens on the same short task (baseline 41.7K)",
        [
            {"label": "Baseline", "sub": "no coach · 1452 s", "value": 41.7, "color": DIM},
            {"label": "Guidance only", "sub": "no NPU call · 1309 s", "value": 34.2, "delta": "−18%", "color": BLUE},
            {"label": "Stats only (NPU)", "sub": "neutral note · 915 s", "value": 25.1, "delta": "−40%", "color": LIME},
            {"label": "Both (= original C)", "sub": "note + directive · 1053 s", "value": 24.9, "delta": "−40%", "color": LIME},
        ],
        "Source: smoke_c1 ablation · n=1 per arm · all arms PASS the oracle",
        fmt=lambda v: f"{v:.1f}", unit="K", highlight=2)

    chart_variance()

    bar_chart(
        "chart-bugfix.svg", "Bugfix C1 · the trap task",
        "No premature 'done' — but overhead on tiny tasks",
        "A visible test that passes with the naive fix; a hidden oracle that catches it",
        [
            {"label": "Baseline", "sub": "hidden oracle 6/6", "value": 82, "color": DIM},
            {"label": "Assist (gated)", "sub": "4 injected / 4 skipped · 6/6", "value": 157, "color": AMBER},
        ],
        "Source: bugfix probe · n=1 per arm · both read spec and implemented last-wins",
        max_val=180, fmt=lambda v: f"{v:g}", unit="s", highlight=None)

    chart_gpu_bw()

    card_baseline()
    card_v061()
    chart_scoreboard()
    card_next()
    end_card()
    thumbs()
    channel_assets()
    print("SVG assets written to", EP, "and", CH)


if __name__ == "__main__":
    main()
