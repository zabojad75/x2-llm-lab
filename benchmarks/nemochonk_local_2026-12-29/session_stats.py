#!/usr/bin/env python3
"""Session statistics for a local opencode M4p2 run (same shape as
benchmarks/nemochonk_local_2026-12-28/*/session_stats.json).

Usage: session_stats.py <session_id> [out.json]
"""
import json
import sqlite3
import statistics
import sys
from datetime import datetime
from pathlib import Path

sid = sys.argv[1]
out = Path(sys.argv[2]) if len(sys.argv) > 2 else None

con = sqlite3.connect("file:/home/fabien/.local/share/opencode/opencode.db?mode=ro", uri=True)
con.row_factory = sqlite3.Row
s = con.execute("select * from session_v2 where id=?", (sid,)).fetchone()
if s is None:
    sys.exit(f"session {sid} not found")


def ts_to_iso(ms):
    return datetime.fromtimestamp(ms / 1000).isoformat() if ms else None


model = json.loads(s["model"]) if s["model"] else {}
msgs = con.execute(
    "select type, count(*) n from session_message where session_id=? group by type", (sid,)
).fetchall()
parts = con.execute(
    "select type, count(*) n from session_part where session_id=? group by type", (sid,)
).fetchall()
part_agg = con.execute(
    "select coalesce(sum(json_extract(data,'$.type')='reasoning'),0) r,"
    " coalesce(sum(json_extract(data,'$.type')='text'),0) t,"
    " coalesce(sum(json_extract(data,'$.type')='tool'),0) c"
    " from session_part where session_id=?", (sid,)
).fetchone()
t0, t1 = s["time_created"], s["time_updated"]
jobs = []
for p in sorted(Path("/home/fabien/llmnpu/run").glob("jobs-*.jsonl")):
    for line in p.open():
        try:
            j = json.loads(line)
        except Exception:
            continue
        if t0 <= (j.get("ts") or 0) * 1000 <= t1:
            jobs.append(j)
dec, pre, compl, prompt, cached = [], [], 0, 0, 0
for j in jobs:
    u = j.get("usage") or {}
    t = j.get("timings") or {}
    compl += u.get("completion_tokens", 0)
    prompt += u.get("prompt_tokens", 0)
    cached += (u.get("prompt_tokens_details") or {}).get("cached_tokens", 0)
    if t.get("predicted_per_second"):
        dec.append(t["predicted_per_second"])
    if t.get("prompt_per_second"):
        pre.append(t["prompt_per_second"])


def stats(v):
    if not v:
        return {"n": 0}
    return {
        "n": len(v),
        "median": round(statistics.median(v), 3),
        "min": round(min(v), 3),
        "max": round(max(v), 3),
    }


res = {
    "session": {
        "id": s["id"],
        "title": s["title"],
        "model": model,
        "tokens_input": s["tokens_input"],
        "tokens_output": s["tokens_output"],
        "tokens_reasoning": s["tokens_reasoning"],
        "tokens_cache_read": s["tokens_cache_read"],
        "tokens_cache_write": s["tokens_cache_write"],
        "cost_reported": s["cost"],
        "time_created": ts_to_iso(t0),
        "time_updated": ts_to_iso(t1),
        "wall_seconds": (t1 - t0) / 1000 if t0 and t1 else None,
        "messages": {r["type"]: r["n"] for r in msgs},
        "parts": {r["type"]: r["n"] for r in parts},
    },
    "jobs_in_session": {
        "jobs": len(jobs),
        "completion_tokens": compl,
        "prompt_tokens": prompt,
        "cached_prompt_tokens": cached,
        "duration_s_sum": round(sum(j.get("duration") or 0 for j in jobs), 1),
        "decode_tps": stats(dec),
        "prefill_tps": stats(pre),
    },
}
text = json.dumps(res, indent=2)
print(text)
if out:
    out.write_text(text + "\n")
