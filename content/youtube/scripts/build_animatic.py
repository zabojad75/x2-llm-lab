#!/usr/bin/env python3
"""Build a 1080p draft animatic of EP.01 from the generated TTS timing + PNG cards.

No screen captures needed: this is a complete timed cuts draft (cards/charts + voiceover)
so the edit points, pacing and script can be reviewed before recording b-roll.
Requires ffmpeg in ~/.local/bin or PATH (see content/youtube/channel/editing-guide.md).
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

EP = Path(__file__).resolve().parents[1] / "ep01-faster-local-ai"
PNG = EP / "assets" / "png"
AUDIO = EP / "audio"
DRAFT = EP / "draft"

# (first_sentence_idx, last_sentence_idx, asset)
CUES = [
    (0, 6, "title-card"),
    (7, 11, "chapter-01-setup"),
    (12, 18, "card-baseline"),
    (19, 26, "chapter-02-deadend"),
    (27, 30, "chapter-03-thinkingcap"),
    (31, 31, "chart-m4p2-wall"),
    (32, 34, "chart-m4p2-tokens"),
    (35, 37, "chart-m4p2-turns"),
    (38, 39, "chart-m4p2-wall"),
    (40, 45, "chapter-03-thinkingcap"),
    (46, 49, "chapter-04-bmoe"),
    (50, 53, "chart-gpu-bw"),
    (54, 58, "chapter-04-bmoe"),
    (59, 66, "card-v061"),
    (67, 68, "chapter-04-bmoe"),
    (69, 72, "chapter-05-npu"),
    (73, 80, "chapter-05-npu"),
    (81, 82, "chart-m4p2-wall"),
    (83, 83, "chart-m4p2-turns"),
    (84, 84, "chart-m4p2-wall"),
    (85, 85, "chart-m4p2-tokens"),
    (86, 86, "chart-time-split"),
    (87, 88, "chapter-06-tests"),
    (89, 91, "chart-ablation"),
    (92, 97, "chapter-06-tests"),
    (98, 102, "chart-variance"),
    (103, 107, "chart-bugfix"),
    (108, 111, "chapter-06-tests"),
    (112, 114, "chapter-07-scoreboard"),
    (115, 121, "chart-scoreboard"),
    (122, 122, "chapter-08-next"),
    (123, 127, "card-next"),
    (128, 134, "end-card"),
]


def fmt_ts(sec: float, srt: bool = False) -> str:
    ms = int(round(sec * 1000))
    h, ms = divmod(ms, 3600000)
    m, ms = divmod(ms, 60000)
    s, ms = divmod(ms, 1000)
    if srt:
        return f"{h:02d}:{m:02d}:{s:02d},{ms:03d}"
    return f"{h:02d}:{m:02d}:{s:02d}"


def build_captions(raw_text: str, timing: dict, out_srt: Path):
    """Paragraph-level proportional caption timing with original (un-normalized) text."""
    raw_paras = [p.strip() for p in re.split(r"\n\s*\n", raw_text.strip()) if p.strip()]
    sents = timing["sentences"]
    # paragraph boundaries from timing sentences
    by_para: dict[int, list[dict]] = {}
    for s in sents:
        by_para.setdefault(s["paragraph"], []).append(s)
    cues = []
    for pi, raw in enumerate(raw_paras):
        ps = by_para.get(pi)
        if not ps:
            continue
        p_start, p_end = ps[0]["start"], ps[-1]["end"]
        # split paragraph into caption-sized pieces at sentence punctuation then wrap length
        pieces = [x.strip() for x in re.split(r'(?<=[.!?])\s+', raw) if x.strip()]
        # further split long pieces on comma/semicolon for readability
        final = []
        for piece in pieces:
            if len(piece) <= 110:
                final.append(piece)
            else:
                parts = re.split(r'(?<=[,;:])\s+', piece)
                buf = ""
                for part in parts:
                    if buf and len(buf) + 1 + len(part) > 100:
                        final.append(buf)
                        buf = part
                    else:
                        buf = (buf + " " + part).strip()
                if buf:
                    final.append(buf)
        total_chars = sum(len(x) for x in final) or 1
        t = p_start
        for piece in final:
            dur = (p_end - p_start) * len(piece) / total_chars
            cues.append((t, t + dur, piece))
            t += dur
    # write SRT
    def wrap_line(s: str, width=84) -> str:
        words = s.split()
        lines, cur = [], ""
        for w in words:
            if cur and len(cur) + 1 + len(w) > width:
                lines.append(cur)
                cur = w
            else:
                cur = (cur + " " + w).strip()
        if cur:
            lines.append(cur)
        return "\n".join(lines)

    out = []
    for i, (a, b, text) in enumerate(cues, 1):
        out.append(f"{i}\n{fmt_ts(a, True)} --> {fmt_ts(b, True)}\n{wrap_line(text)}\n")
    out_srt.write_text("\n".join(out))
    return len(cues)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--voice", default="michael")
    ap.add_argument("--ffmpeg", default=str(Path.home() / ".local" / "bin" / "ffmpeg"))
    ap.add_argument("--no-video", action="store_true")
    args = ap.parse_args()

    timing = json.loads((AUDIO / f"timing_{args.voice}.json").read_text())
    sents = timing["sentences"]
    total = timing["total_seconds"]

    # cues -> absolute slide intervals
    slides = []
    for a, b, asset in CUES:
        start = sents[a]["start"]
        end = sents[b]["end"]
        slides.append((start, end, asset))
    # enforce contiguous boundaries (gap filled by previous slide, final to total)
    norm_slides = []
    for i, (start, end, asset) in enumerate(slides):
        if i == 0:
            start = 0.0
        next_start = slides[i + 1][0] if i + 1 < len(slides) else total + 0.4
        dur = max(0.2, next_start - start)
        norm_slides.append((start, dur, asset))

    DRAFT.mkdir(exist_ok=True)
    concat_lines = []
    for start, dur, asset in norm_slides:
        p = PNG / f"{asset}.png"
        if not p.exists():
            sys.exit(f"missing asset {p}")
        concat_lines.append(f"file '{p}'\nduration {dur:.3f}")
    # concat demuxer wants last file repeated
    concat_lines.append(f"file '{PNG / norm_slides[-1][2]}.png'")
    list_file = DRAFT / f"slides_{args.voice}.txt"
    list_file.write_text("\n".join(concat_lines) + "\n")
    (DRAFT / f"cues_{args.voice}.json").write_text(json.dumps(
        [{"start": round(s, 3), "duration": round(d, 3), "asset": a} for s, d, a in norm_slides], indent=2))

    raw = (EP / "voiceover.txt").read_text()
    srt = AUDIO / f"captions_ep01_{args.voice}.srt"
    n_caps = build_captions(raw, timing, srt)
    print(f"cues: {len(norm_slides)} slides, captions: {n_caps} -> {srt}")

    if args.no_video:
        return
    wav = AUDIO / f"vo_ep01_{args.voice}.wav"
    out_mp4 = DRAFT / f"animatic_ep01_{args.voice}.mp4"
    cmd = [
        args.ffmpeg, "-y", "-hide_banner", "-loglevel", "error",
        "-f", "concat", "-safe", "0", "-i", str(list_file),
        "-i", str(wav),
        "-vf", "scale=1920:1080:flags=lanczos,format=yuv420p",
        "-c:v", "libx264", "-preset", "veryfast", "-tune", "stillimage", "-r", "30",
        "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2",
        "-af", "loudnorm=I=-16:TP=-1.5:LRA=11",
        "-t", f"{total + 0.4:.3f}",
        "-movflags", "+faststart",
        str(out_mp4),
    ]
    print("ffmpeg ...")
    subprocess.run(cmd, check=True)
    print("WROTE", out_mp4, f"{out_mp4.stat().st_size/1e6:.1f} MB")


if __name__ == "__main__":
    main()
