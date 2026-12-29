#!/usr/bin/env python3
"""Parity harness: Python panel (:8188) vs Rust panel (:8190).

Usage: python3 panel-rs/tests/parity_check.py [py_port] [rs_port]

Compares HTML, /api/* routes, security guards and the WebUI proxy. Floats are
compared with a relative tolerance (serde_json vs Python render the same f64
with a 1-ULP difference in the last decimal digit).
"""
import http.client
import json
import math
import sys
import urllib.parse

PY = int(sys.argv[1]) if len(sys.argv) > 1 else 8188
RS = int(sys.argv[2]) if len(sys.argv) > 2 else 8190

ok = fail = 0


def close(a, b, tol=1e-12):
    if isinstance(a, bool) or isinstance(b, bool):
        return a == b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        if a == b:
            return True
        return math.isclose(a, b, rel_tol=tol, abs_tol=1e-12)
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return set(a) == set(b) and all(close(a[k], b[k], tol) for k in a)
    if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
        return len(a) == len(b) and all(close(x, y, tol) for x, y in zip(a, b))
    return a == b


def req(port, method, path, headers=None, body=None):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=15)
    c.request(method, path, body=body, headers=headers or {})
    r = c.getresponse()
    data = r.read()
    hdrs = {k.lower(): v for k, v in r.getheaders()}
    c.close()
    return r.status, hdrs, data


def check(name, a, b):
    global ok, fail
    if close(a, b):
        ok += 1
        print(f"PASS {name}")
    else:
        fail += 1
        print(f"FAIL {name}\n  py: {str(a)[:200]}\n  rs: {str(b)[:200]}")


def jbody(b):
    try:
        return json.loads(b)
    except Exception:
        return b


# 1. static panel page
s1, h1, b1 = req(PY, "GET", "/panel")
s2, h2, b2 = req(RS, "GET", "/panel")
check("panel status", s1, s2)
check("panel html identical", b1, b2)
check("panel content-type", h1.get("content-type"), h2.get("content-type"))

# 2. /api/status shape + live values that are already ported
s1, _, b1 = req(PY, "GET", "/api/status")
s2, _, b2 = req(RS, "GET", "/api/status")
j1, j2 = jbody(b1), jbody(b2)
check("status code", s1, s2)
check("status top keys", sorted(j1), sorted(j2))
for k in ("gpu", "cpu", "npu", "stt"):
    check(f"status.{k} keys", sorted(j1[k]), sorted(j2[k]))
check("status.jobs_llm counts", j1.get("jobs_llm"), j2.get("jobs_llm"))
check(
    "status llm job cards",
    [x for x in j1["jobs"] if x.get("kind") == "llm"],
    [x for x in j2["jobs"] if x.get("kind") == "llm"],
)
check("status.gateway", j1.get("gateway"), j2.get("gateway"))
check("status.decide_up", j1.get("decide_up"), j2.get("decide_up"))
check("status.models catalog", j1.get("models"), j2.get("models"))
for lane, keys in (
    ("gpu", ("up", "model", "model_file", "state", "ctx")),
    ("cpu", ("up", "model", "model_file", "state", "ctx")),
    ("npu", ("up", "loaded", "state")),
    ("stt", ("engine", "up", "state")),
):
    for key in keys:
        check(f"status.{lane}.{key}", j1.get(lane, {}).get(key), j2.get(lane, {}).get(key))
check("jobs registry empty/equal", jbody(req(PY, "GET", "/api/jobs")[2]), jbody(req(RS, "GET", "/api/jobs")[2]))

# 3. /api/ctx/estimate: every complete model, plus FastAPI validation errors.
for entry in j1.get("models", []):
    if entry.get("partial"):
        continue
    query = urllib.parse.urlencode({"model": entry["name"], "ctx": entry["default_ctx"]})
    s1, _, b1 = req(PY, "GET", "/api/ctx/estimate?" + query)
    s2, _, b2 = req(RS, "GET", "/api/ctx/estimate?" + query)
    check(f"ctx/estimate {entry['name']}", (s1, jbody(b1)), (s2, jbody(b2)))

sample_model = j1.get("models", [{}])[0].get("name", "missing.gguf")
for query in [
    "",
    "?ctx=1024",
    "?" + urllib.parse.urlencode({"model": sample_model}),
    "?" + urllib.parse.urlencode({"model": sample_model, "ctx": "abc"}),
    "?" + urllib.parse.urlencode({"model": sample_model, "ctx": "1.5"}),
    "?" + urllib.parse.urlencode({"model": sample_model, "ctx": 511}),
    "?" + urllib.parse.urlencode({"model": sample_model, "ctx": 262145}),
    "?" + urllib.parse.urlencode({"model": "../secret.gguf", "ctx": 1024}),
    "?" + urllib.parse.urlencode({"model": "missing.gguf", "ctx": 1024}),
]:
    s1, _, b1 = req(PY, "GET", "/api/ctx/estimate" + query)
    s2, _, b2 = req(RS, "GET", "/api/ctx/estimate" + query)
    check(f"ctx/estimate error {query}", (s1, jbody(b1)), (s2, jbody(b2)))

# 4. /api/jobs/history
for q in [
    "",
    "?limit=5",
    "?model=NemoChonk",
    "?start=2026-12-20&end=2026-12-23&limit=1000",
    "?start=2026-12-01",
    "?start=not-a-date",
]:
    s1, _, b1 = req(PY, "GET", "/api/jobs/history" + q)
    s2, _, b2 = req(RS, "GET", "/api/jobs/history" + q)
    check(f"jobs/history{q}", (s1, jbody(b1)), (s2, jbody(b2)))

# 4. constants + logs
check("quantize/targets", jbody(req(PY, "GET", "/api/quantize/targets")[2]), jbody(req(RS, "GET", "/api/quantize/targets")[2]))
for q in ["/api/logs/gpu?n=3", "/api/logs/npu?n=2", "/api/logs/bogus", "/api/logs/gpu?n=0"]:
    s1, _, b1 = req(PY, "GET", q)
    s2, _, b2 = req(RS, "GET", q)
    check(f"logs {q}", (s1, jbody(b1)), (s2, jbody(b2)))

# 5. security guards
s1, _, b1 = req(PY, "GET", "/api/status", {"Host": f"evil.example:{PY}"})
s2, _, b2 = req(RS, "GET", "/api/status", {"Host": f"evil.example:{RS}"})
check("host guard (DNS rebinding)", (s1, jbody(b1)), (s2, jbody(b2)))

s1, _, b1 = req(PY, "POST", "/api/jobs/nope/cancel")
s2, _, b2 = req(RS, "POST", "/api/jobs/nope/cancel")
check("write guard: POST w/o header", (s1, jbody(b1)), (s2, jbody(b2)))

s1, _, b1 = req(PY, "POST", "/api/jobs/nope/cancel", {"X-LLMNPU": "1"})
s2, _, b2 = req(RS, "POST", "/api/jobs/nope/cancel", {"X-LLMNPU": "1"})
check("write guard: POST + header -> 404", (s1, jbody(b1)), (s2, jbody(b2)))

s1, _, b1 = req(PY, "GET", "/api/jobs/nope/cancel")
s2, _, b2 = req(RS, "GET", "/api/jobs/nope/cancel")
check("GET on POST route falls through to proxy", s1, s2)
s1, _, _ = req(PY, "GET", "/api/gpu/stop")
s2, _, _ = req(RS, "GET", "/api/gpu/stop")
check("GET on GPU stop route falls through to proxy", s1, s2)

write_routes = [
    "/api/gpu/start",
    "/api/gpu/stop",
    "/api/gpu/restart",
    "/api/cpu/start",
    "/api/cpu/stop",
    "/api/cpu/restart",
    "/api/models/delete",
    "/api/decide/start",
    "/api/npu/start",
    "/api/npu/stop",
    "/api/npu/restart",
    "/api/stt/start",
    "/api/stt/stop",
    "/api/stt/restart",
    "/api/download",
    "/api/quantize",
    "/api/npu/pull",
]
for path in write_routes:
    s1, _, b1 = req(PY, "POST", path)
    s2, _, b2 = req(RS, "POST", path)
    check(f"write guard {path}", (s1, jbody(b1)), (s2, jbody(b2)))

# Validation-only POST probes (all invalid/non-mutating; never start/stop a lane).
safe_model = j1.get("models", [{}])[0].get("name", "missing.gguf")
header = {"X-LLMNPU": "1"}
safe_queries = [
    "/api/gpu/start?model=missing.gguf",
    "/api/gpu/start?model=../x",
    "/api/gpu/start",
    f"/api/gpu/start?model={safe_model}&ctx=abc",
    f"/api/gpu/start?model={safe_model}&ctx=511",
    "/api/cpu/start?model=missing.gguf",
    "/api/cpu/start",
    "/api/gpu/restart",
    "/api/cpu/restart?model=missing.gguf",
    "/api/cpu/restart?model=../x",
    "/api/models/delete?model=missing.gguf",
    "/api/models/delete",
    "/api/jobs/nope/cancel",
    "/api/download?url=bad",
    "/api/download",
    "/api/quantize?model=missing.gguf&quant=Q4_K_M",
    f"/api/quantize?model={safe_model}&quant=BOGUS",
    "/api/quantize",
    "/api/npu/pull?repo=bad",
    "/api/npu/pull",
]
for path in safe_queries:
    s1, _, b1 = req(PY, "POST", path, header)
    s2, _, b2 = req(RS, "POST", path, header)
    check(f"validation {path}", (s1, jbody(b1)), (s2, jbody(b2)))

# 6. proxy pass-through (root, unmatched /api, auth paths)
for path in ["/", "/api/nonexistent", "/auth/nope"]:
    s1, _, b1 = req(PY, "GET", path)
    s2, _, b2 = req(RS, "GET", path)
    check(f"proxy GET {path} status", s1, s2)
    check(f"proxy GET {path} body", b1, b2)

# 7. unmatched /api with a foreign Host is NOT host-guarded (WebUI namespace)
sn, _, _ = req(RS, "GET", "/api/nonexistent")
se, _, _ = req(RS, "GET", "/api/nonexistent", {"Host": f"evil.example:{RS}"})
check("unmatched /api not host-guarded", (sn, se), (sn, sn))

print(f"\n== {ok} passed, {fail} failed ==")
sys.exit(1 if fail else 0)
