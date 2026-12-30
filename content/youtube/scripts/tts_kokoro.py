#!/usr/bin/env python3
"""Local TTS for X2 LLM Lab voiceovers using sherpa-onnx Kokoro (82M, CPU).

Why the extra lexicon work: the Kokoro multi-lang v1.0 lexicon is missing many
inflected words (tokens, minutes, ...) and all tech terms; sherpa-onnx silently
skips OOV words. We normalize text (numbers, acronyms, names) and generate
missing lexicon entries from espeak-ng (bundled in piper-tts) mapped onto the
Kokoro phoneme alphabet, so nothing is dropped.

Usage:
  .venv/bin/python scripts/tts_kokoro.py --text ../ep01-faster-local-ai/voiceover.txt \
      --out-dir ../ep01-faster-local-ai/audio --voice-id 16 --voice-name michael

Requirements (see requirements-tts.txt):
  models in ~/.cache/x2lab-tts/kokoro-multi-lang-v1_0
  (https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_0.tar.bz2)
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import time
import wave
from pathlib import Path

import numpy as np
import sherpa_onnx

BASE = Path.home() / ".cache" / "x2lab-tts" / "kokoro-multi-lang-v1_0"

ONES = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
        "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen",
        "seventeen", "eighteen", "nineteen"]
TENS = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"]


def below1000(n: int) -> list[str]:
    out = []
    if n >= 100:
        out += [ONES[n // 100], "hundred"]
        n %= 100
    if n >= 20:
        out.append(TENS[n // 10])
        n %= 10
    if n:
        out.append(ONES[n])
    return out


def num2words(n: int) -> str:
    if n == 0:
        return "zero"
    out = []
    for scale, name in [(10**9, "billion"), (10**6, "million"), (1000, "thousand")]:
        if n >= scale:
            out += below1000(n // scale) + [name]
            n %= scale
    if n:
        out += below1000(n)
    return " ".join(out)


def expand_num(m: re.Match) -> str:
    s = m.group(0).replace(",", "")
    if "." in s:
        a, b = s.split(".", 1)
        return num2words(int(a)) + " point " + " ".join(ONES[int(d)] for d in b)
    return num2words(int(s))


def normalize_text(t: str) -> str:
    t = t.replace("—", ", ").replace("×", " times ")
    t = t.replace('"', " ").replace("“", " ").replace("”", " ")
    # possessives the lexicon cannot handle -> rephrase or drop clitic
    t = t.replace("the model's expert layers", "the expert layers of the model")
    t = t.replace("NemoChonk's slow prefill", "the slow prefill of NemoChonk")
    t = t.replace("the GPU's memory layout", "the memory layout of the GPU")
    t = t.replace("the CPU's speed", "the speed of the CPU")
    repl = {
        "v0.61.0": "version zero point six one",
        "v0.60.0": "version zero point six zero",
        "GiB/s": "gigabytes per second",
        "GiB": "gigabytes",
        "GPUOpenCL": "G P U Open C L",
        "OpenCL": "Open C L",
        "GPU": "G P U", "CPU": "C P U", "NPU": "N P U",
        "Qwen4-35B": "Kwen four thirty five B",
        "Qwen4": "Kwen four",
        "NemoChonk-95B": "Nemo Chonk ninety five B",
        "NemoChonk's": "Nemo Chonks",
        "NemoChonk": "Nemo Chonk",
        "BigMoeOnEdge": "Big Moe On Edge",
        "ThinkingCap": "Thinking Cap",
        "M4p2": "M four P two",
        "X2": "X two",
        "x86": "x eighty six",
    }
    for k, v in repl.items():
        t = t.replace(k, v)
    # 30B-class -> "30 B class" -> number expansion
    t = re.sub(r"(\d+)B\b", r"\1 B", t)
    # hyphen right after a number: 1.2-billion, 80-second
    t = re.sub(r"(\d)-", r"\1 ", t)
    t = re.sub(r"\d[\d,]*(?:\.\d+)?", expand_num, t)
    # last-resort possessive clitic strip (keeps the noun audible)
    t = re.sub(r"([A-Za-z])'s\b", r"\1", t)
    return t


class EspeakToKokoro:
    MAP = {"eɪ": "A", "aɪ": "I", "oʊ": "O", "ɔɪ": "Y", "aʊ": "W", "əʊ": "Q",
           "tʃ": "ʧ", "dʒ": "ʤ", "iː": "i", "uː": "u", "ɔː": "ɔ", "ɑː": "ɑ",
           "ɜː": "ɜ", "ɝ": "ɜ"}

    def __init__(self, base: Path):
        from piper_tts.phonemize_espeak import EspeakPhonemizer
        self.p = EspeakPhonemizer()
        self.tokens = set()
        for line in open(base / "tokens.txt"):
            line = line.strip()
            if line:
                self.tokens.add(line.split()[0])

    def __call__(self, word: str) -> str:
        res = self.p.phonemize("en-us", word)
        s = "".join(res[0]) if res else ""
        out, i = [], 0
        while i < len(s):
            if s[i] == " ":
                out.append(" ")
                i += 1
                continue
            two = s[i:i + 2]
            if two in self.MAP:
                out.append(self.MAP[two])
                i += 2
                continue
            ch = s[i]
            if ch in ("ː", "ʲ", "ʰ"):
                i += 1
                continue
            if ch in self.tokens:
                out.append(ch)
                i += 1
                continue
            i += 1  # drop unmappable diacritic
        return " ".join(x for x in out if x.strip())


def build_custom_lexicon(text: str, base: Path, out_path: Path) -> list[str]:
    lex = set()
    for lf in ("lexicon-us-en.txt", "lexicon-gb-en.txt"):
        for line in open(base / lf):
            w = line.split(" ", 1)[0].strip().lower()
            if w:
                lex.add(w)
    oov = set()
    for w in re.findall(r"[a-zA-Z]+(?:'[a-zA-Z]+)?", text.lower()):
        w2 = w[:-2] if w.endswith("'s") else w
        if w2 not in lex:
            oov.add(w2)
    conv = EspeakToKokoro(base)
    lines = []
    for w in sorted(oov):
        ph = conv(w)
        if ph:
            lines.append(f"{w} {ph}")
    out_path.write_text("\n".join(lines) + "\n")
    return sorted(oov)


def split_sentences(paragraph: str) -> list[str]:
    # split on sentence punctuation followed by space + capital/quote, keep punctuation
    parts = re.split(r'(?<=[.!?])\s+(?=[A-Z"“\'0-9])', paragraph.strip())
    return [p.strip() for p in parts if p.strip()]


def write_wav(path: Path, samples: np.ndarray, sr: int):
    arr = np.clip(samples, -1.0, 1.0)
    pcm = (arr * 32767.0).astype(np.int16)
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(pcm.tobytes())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--text", required=True)
    ap.add_argument("--out-dir", required=True)
    ap.add_argument("--voice-id", type=int, default=16)
    ap.add_argument("--voice-name", default="michael")
    ap.add_argument("--speed", type=float, default=1.0)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--base", default=str(BASE))
    ap.add_argument("--no-audio", action="store_true", help="only normalize + lexicon audit")
    args = ap.parse_args()

    base = Path(args.base)
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)

    raw = Path(args.text).read_text().strip()
    norm = normalize_text(raw)
    custom = out_dir / "lexicon-custom.txt"
    oov = build_custom_lexicon(norm, base, custom)
    print(f"custom lexicon entries: {len(oov)} -> {custom}")
    (out_dir / "normalized_text.txt").write_text(norm)

    if args.no_audio:
        return

    cfg = sherpa_onnx.OfflineTtsConfig(
        model=sherpa_onnx.OfflineTtsModelConfig(
            kokoro=sherpa_onnx.OfflineTtsKokoroModelConfig(
                model=str(base / "model.onnx"),
                voices=str(base / "voices.bin"),
                tokens=str(base / "tokens.txt"),
                data_dir=str(base / "espeak-ng-data"),
                dict_dir=str(base / "dict"),
                lexicon=",".join([str(base / "lexicon-us-en.txt"), str(base / "lexicon-gb-en.txt"), str(custom)]),
            ),
            num_threads=args.threads,
            provider="cpu",
        ),
        max_num_sentences=1,
    )
    t0 = time.time()
    tts = sherpa_onnx.OfflineTts(cfg)
    sr = tts.sample_rate
    print(f"model loaded in {time.time()-t0:.1f}s (sr={sr}, voice id={args.voice_id} {args.voice_name})")

    paras = [p.strip() for p in re.split(r"\n\s*\n", raw.strip()) if p.strip()]
    # Use the normalized paragraphs split the same way (normalize whole text first keeps blank lines)
    nparas = [p.strip() for p in re.split(r"\n\s*\n", norm.strip()) if p.strip()]
    assert len(paras) == len(nparas), (len(paras), len(nparas))

    para_dir = out_dir / f"paragraphs_{args.voice_name}"
    para_dir.mkdir(exist_ok=True)
    seg_dir = out_dir / f"sentences_{args.voice_name}"
    seg_dir.mkdir(exist_ok=True)

    timeline = []
    combined = [np.zeros(int(sr * 0.35), dtype=np.float32)]
    t_all = time.time()
    cursor = len(combined[0]) / sr
    for pi, (ptxt, nptxt) in enumerate(zip(paras, nparas)):
        sents = split_sentences(nptxt)
        p_audio = [np.zeros(int(sr * 0.35), dtype=np.float32)] if pi > 0 else []
        for si, sent in enumerate(sents):
            audio = tts.generate(sent, sid=args.voice_id, speed=args.speed)
            samples = np.array(audio.samples, dtype=np.float32)
            if len(samples) == 0:
                print("WARNING empty audio for", sent[:60], file=sys.stderr)
                continue
            # trim excess trailing silence (keep 0.12 s)
            # (Kokoro output usually already tight; leave as is)
            start = cursor + sum(len(a) for a in p_audio) / sr
            dur = len(samples) / sr
            timeline.append({
                "index": len(timeline), "paragraph": pi, "sentence": si,
                "text": sent, "start": round(start, 3), "end": round(start + dur, 3),
                "duration": round(dur, 3),
            })
            sf = seg_dir / f"seg_{len(timeline)-1:04d}.wav"
            write_wav(sf, samples, sr)
            p_audio.append(samples)
            # short pause between sentences
            p_audio.append(np.zeros(int(sr * 0.10), dtype=np.float32))
        # paragraph pause
        p_audio.append(np.zeros(int(sr * 0.35), dtype=np.float32))
        para_samples = np.concatenate(p_audio) if p_audio else np.zeros(0, dtype=np.float32)
        write_wav(para_dir / f"para_{pi:02d}.wav", para_samples, sr)
        combined.append(para_samples)
        cursor += len(para_samples) / sr
        print(f"  para {pi+1}/{len(paras)}: {len(para_samples)/sr:5.1f}s  total {cursor/60:4.1f} min  ({time.time()-t_all:.0f}s elapsed)")

    full = np.concatenate(combined)
    full_path = out_dir / f"vo_ep01_{args.voice_name}.wav"
    write_wav(full_path, full, sr)
    meta = {
        "voice": args.voice_name, "singer_id": args.voice_id, "speed": args.speed,
        "sample_rate": sr, "total_seconds": round(len(full) / sr, 3),
        "paragraphs": [
            {"index": i, "text": p, "normalized": np_}
            for i, (p, np_) in enumerate(zip(paras, nparas))
        ],
        "sentences": timeline,
    }
    (out_dir / f"timing_{args.voice_name}.json").write_text(json.dumps(meta, indent=2))
    print(f"WROTE {full_path}  total {len(full)/sr:.1f}s = {len(full)/sr/60:.2f} min  (synth {time.time()-t0:.0f}s)")


if __name__ == "__main__":
    main()
