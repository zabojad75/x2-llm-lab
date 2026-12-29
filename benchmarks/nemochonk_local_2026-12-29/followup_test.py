#!/usr/bin/env python3
"""Two-turn follow-up test: how many prompt tokens are re-prefilled on turn 2
(prefix/context reuse) and how fast the follow-up decodes.

Usage: followup_test.py <base_url> <model_id>
"""
import json
import sys
import time
import urllib.request

url = sys.argv[1].rstrip("/")
model = sys.argv[2]

sys_text = (
    "You are a careful coding assistant working on a local LLM stack for a Snapdragon Windows "
    "laptop. Follow the user's instructions precisely and keep answers short. "
) * 30
u1 = (
    "Explain in three short paragraphs how mixture-of-experts routing works: the router, top-k "
    "selection, load balancing, and why only some parameters are active per token. "
) * 5
msgs1 = [{"role": "system", "content": sys_text}, {"role": "user", "content": u1}]


def chat(msgs, max_tokens):
    body = json.dumps({
        "model": model,
        "messages": msgs,
        "max_tokens": max_tokens,
        "temperature": 0,
    }).encode()
    req = urllib.request.Request(
        url + "/v1/chat/completions",
        data=body,
        headers={"Content-Type": "application/json"},
    )
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=1800) as resp:
        d = json.load(resp)
    d["_wall"] = time.time() - t0
    return d


def line(label, d):
    t = d.get("timings", {})
    u = d.get("usage", {})
    cached = (u.get("prompt_tokens_details") or {}).get("cached_tokens")
    print(
        f"{label}: prompt_tokens={u.get('prompt_tokens')} cached={cached} "
        f"prompt_n={t.get('prompt_n')} cache_n={t.get('cache_n')} "
        f"pp={t.get('prompt_per_second')} tg={t.get('predicted_per_second')} "
        f"wall={d['_wall']:.1f}s completion_tokens={u.get('completion_tokens')}"
    )
    sys.stdout.flush()


r1 = chat(msgs1, 64)
line("turn1", r1)
msg1 = (r1.get("choices") or [{}])[0].get("message", {})
a1 = msg1.get("content") or msg1.get("reasoning_content") or "OK"
msgs2 = msgs1 + [
    {"role": "assistant", "content": a1},
    {"role": "user", "content": "Now give a one-sentence summary of that."},
]
r2 = chat(msgs2, 48)
line("turn2", r2)
