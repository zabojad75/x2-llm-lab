#!/usr/bin/env python3
"""spec_ab_35b.py — A/B bench of speculative-decoding configs on Qwen3.6-35B.

Motivation: the server log showed `draft acceptance = 0.22` with the default
`--spec-type ngram-mod` on this model (Session 7 measured a 3.4x win from
ngram-mod, but that was the 30B MoE on code edits). This script restarts the
Windows llama-server once per config, replays the same three prompts and
records real generation speed + acceptance, so the default can be chosen from
data instead of a flag copied across models.

Usage (from WSL, GPU lane must be free; the script restores your loaded model):

    python3 scripts/spec_ab_35b.py

Outputs:
    benchmarks/spec_ab_35b_<date>.jsonl   one row per (config, prompt)
    logs/spec_ab_<config>.log           raw server logs per config

After the run the model loaded before the bench is restarted via the panel API
(the only reliable way to launch a windowless server that outlives its shell).
"""
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

WIN = Path("/mnt/c/Users/fabie/llmnpu")
BIN = WIN / "pkg-opencl" / "bin" / "llama-server.exe"
TASKKILL = Path("/mnt/c/Windows/System32/taskkill.exe")
MODEL = WIN / "models" / "Qwen_Qwen3.6-35B-A3B-Q4_K_M.gguf"
ALIAS = "Qwen_Qwen3.6-35B-A3B"
PORT = 8081
CTX = 32768
PANEL = "http://127.0.0.1:8188"
OUT = Path(__file__).resolve().parent.parent / "benchmarks"
LOGS = Path(__file__).resolve().parent.parent / "logs"

# config name -> extra llama-server args on top of the common ones
CONFIGS = {
    "none": ["--spec-type", "none"],
    "ngram-mod": ["--spec-type", "ngram-mod"],
    "mod-match12": ["--spec-type", "ngram-mod", "--spec-ngram-mod-n-match", "12"],
    "mod-short-draft": ["--spec-type", "ngram-mod",
                        "--spec-ngram-mod-n-min", "8",
                        "--spec-ngram-mod-n-max", "24"],
}

FILE_A = """\
def parse_config(path):
    data = open(path).read()
    lines = data.split("\\n")
    out = {}
    for line in lines:
        if "=" in line:
            k, v = line.split("=", 1)
            out[k.strip()] = v.strip()
    return out


def load_users(path):
    cfg = parse_config(path)
    return cfg.get("users", "").split(",")


def main():
    cfg = parse_config("app.ini")
    for k, v in cfg.items():
        print(k, "=", v)
"""

PROMPTS = [
    ("edit-skip-comments", FILE_A +
     "\nChange parse_config so it skips blank lines and full-line '# ' comments,\n"
     "and strips inline ' # ' comments. Return the COMPLETE modified file only, no explanation."),
    ("edit-rename", FILE_A +
     "\nRename parse_config to read_settings everywhere and add a short docstring.\n"
     "Return the COMPLETE modified file only, no explanation."),
    ("fresh-story", "Write a short story about a robot learning to bake bread."),
]

MAX_TOKENS = 256


def gateway_ip():
    """Windows host address from WSL (NAT mode: the default route gateway)."""
    try:
        with open("/proc/net/route") as fh:
            for line in fh.readlines()[1:]:
                parts = line.split()
                if len(parts) > 2 and parts[1] == "00000000":
                    gw = ".".join(str(b) for b in reversed(bytes.fromhex(parts[2])))
                    return gw or "127.0.0.1"
    except OSError:
        pass
    return "127.0.0.1"


HOST = gateway_ip()


def wait_health(timeout=240):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://{HOST}:{PORT}/health", timeout=2) as r:
                if r.status == 200:
                    return True
        except Exception:
            pass
        time.sleep(1)
    return False


def stop_server():
    subprocess.run([str(TASKKILL), "/IM", "llama-server.exe", "/F"],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    deadline = time.time() + 30
    while time.time() < deadline:
        try:
            with urllib.request.urlopen(f"http://{HOST}:{PORT}/health", timeout=1):
                time.sleep(0.5)
        except Exception:
            return
    print("warning: old server still answering after taskkill", file=sys.stderr)


def start_server(config, spec_args):
    log_path = LOGS / f"spec_ab_{config}.log"
    cmd = [
        str(BIN), "-m", str(MODEL).replace("/mnt/c/", "C:\\").replace("/", "\\"),
        "--alias", ALIAS, "-ngl", "99", "-c", str(CTX), "-fa", "on",
        "-t", "4", *spec_args, "--host", "0.0.0.0", "--port", str(PORT),
        "--no-webui",
    ]
    log = open(log_path, "wb")
    proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT,
                            stdin=subprocess.DEVNULL)
    if not wait_health():
        proc.kill()
        raise RuntimeError(f"server did not come up for config {config} "
                           f"(see {log_path})")
    return proc, log_path


def ask(prompt, config):
    body = {
        "model": ALIAS,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": MAX_TOKENS,
        "temperature": 0,
        "stream": False,
        "cache_prompt": False,
        "chat_template_kwargs": {"enable_thinking": False},
    }
    req = urllib.request.Request(
        f"http://{HOST}:{PORT}/v1/chat/completions",
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json"})
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=600) as resp:
        payload = json.loads(resp.read())
    return payload, round(time.time() - t0, 2)


def read_acceptance(log_path, offset):
    """New 'draft acceptance' value in the server log since `offset`."""
    try:
        with open(log_path, "r", errors="ignore") as fh:
            fh.seek(offset)
            chunk = fh.read()
            new_offset = fh.tell()
    except OSError:
        return None, offset
    matches = re.findall(r"draft acceptance = ([0-9.]+)", chunk)
    return (float(matches[-1]) if matches else None), new_offset


def restore():
    """Restart the user's model via the panel (windowless, survives the shell)."""
    print(f"restoring {ALIAS} @ {CTX} via panel ...")
    body = json.dumps({"model": MODEL.name, "ctx": CTX}).encode()
    req = urllib.request.Request(
        f"{PANEL}/api/gpu/restart?model={urllib.parse.quote(MODEL.name)}&ctx={CTX}",
        data=body, method="POST",
        headers={"Content-Type": "application/json", "X-LLMNPU": "1"})
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            print("  panel:", r.status, r.read().decode()[:120])
    except Exception as exc:                      # noqa: BLE001
        print(f"  panel restart failed ({exc}); start it from the panel UI",
              file=sys.stderr)
        return
    if wait_health(240):
        print("  GPU ready again")
    else:
        print("  GPU did not answer /health yet — check the panel", file=sys.stderr)


def main():
    if not MODEL.exists():
        sys.exit(f"missing model: {MODEL}")
    OUT.mkdir(parents=True, exist_ok=True)
    LOGS.mkdir(parents=True, exist_ok=True)
    out_path = OUT / f"spec_ab_35b_{time.strftime('%Y-%m-%d')}.jsonl"
    rows = []
    stop_server()
    try:
        for config, spec_args in CONFIGS.items():
            print(f"\n=== config {config}: {' '.join(spec_args)}")
            proc, log_path = start_server(config, spec_args)
            try:
                offset = os.path.getsize(log_path)
                for prompt_id, prompt in PROMPTS:
                    payload, wall = ask(prompt, config)
                    usage = payload.get("usage") or {}
                    timings = payload.get("timings") or {}
                    acceptance, offset = read_acceptance(log_path, offset)
                    row = {
                        "config": config,
                        "prompt": prompt_id,
                        "wall_s": wall,
                        "completion_tokens": usage.get("completion_tokens"),
                        "prompt_tokens": usage.get("prompt_tokens"),
                        "predicted_per_second": timings.get("predicted_per_second"),
                        "prompt_per_second": timings.get("prompt_per_second"),
                        "draft_acceptance": acceptance,
                        "ts": time.time(),
                    }
                    rows.append(row)
                    print(f"  {prompt_id:18s} tg={row['predicted_per_second'] and round(row['predicted_per_second'], 2)} t/s"
                          f"  pp={row['prompt_per_second'] and round(row['prompt_per_second'], 1)} t/s"
                          f"  acc={acceptance}  wall={wall}s")
            finally:
                proc.kill()
                proc.wait(timeout=15)
                stop_server()
    finally:
        with open(out_path, "a") as fh:
            for row in rows:
                fh.write(json.dumps(row) + "\n")
        restore()

    # summary: mean generation t/s per config (and mean acceptance)
    print(f"\nresults -> {out_path}")
    by = {}
    for row in rows:
        by.setdefault(row["config"], []).append(row)
    print(f"{'config':18s} {'tg t/s mean':>12s} {'vs none':>8s} {'acceptance':>11s}")
    base = None
    for config in CONFIGS:
        vals = [r["predicted_per_second"] for r in by.get(config, [])
                if r["predicted_per_second"]]
        accs = [r["draft_acceptance"] for r in by.get(config, [])
                if r["draft_acceptance"] is not None]
        if not vals:
            continue
        mean = sum(vals) / len(vals)
        if config == "none":
            base = mean
        gain = f"{100 * (mean / base - 1):+.0f}%" if base else ""
        acc = f"{sum(accs) / len(accs):.3f}" if accs else "-"
        print(f"{config:18s} {mean:12.2f} {gain:>8s} {acc:>11s}")


if __name__ == "__main__":
    main()
