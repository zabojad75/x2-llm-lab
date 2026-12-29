#!/usr/bin/env python3
"""Independent M4p2 evaluation: candidate Rust panel vs production oracle.

Compares GET /api/status `models` and GET /api/ctx/estimate across all local
GGUF files, contexts and error cases. Run with the CPU lane stopped so the
oracle's estimate has no live-server anchor.

Usage: m4p2_eval.py [--oracle 8188] [--cand 8191]
"""
import argparse
import http.client
import json
import math
import os
import sys
import urllib.parse

MODELS_DIR = "/mnt/c/Users/fabie/llmnpu/models"

ap = argparse.ArgumentParser()
ap.add_argument("--oracle", type=int, default=8188)
ap.add_argument("--cand", type=int, default=8191)
a = ap.parse_args()


def req(port, path):
    c = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
    c.request("GET", path, headers={"Host": f"127.0.0.1:{port}"})
    r = c.getresponse()
    body = r.read()
    c.close()
    try:
        j = json.loads(body)
    except Exception:
        j = body[:200]
    return r.status, j


def close(a, b, tol=1e-9):
    if isinstance(a, bool) or isinstance(b, bool):
        return a == b
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        if a == b:
            return True
        return math.isclose(a, b, rel_tol=tol, abs_tol=1e-9)
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return set(a) == set(b) and all(close(a[k], b[k], tol) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(close(x, y, tol) for x, y in zip(a, b))
    return a == b


ok = fail = 0


def check(name, x, y):
    global ok, fail
    if close(x, y):
        ok += 1
    else:
        fail += 1
        print(f"FAIL {name}\n  oracle: {str(x)[:220]}\n  cand  : {str(y)[:220]}")


# 1. /api/status models
so, jo = req(a.oracle, "/api/status")
sc, jc = req(a.cand, "/api/status")
check("status code", so, sc)
mo = {m["name"]: m for m in (jo.get("models") or [])}
mc = {m["name"]: m for m in (jc.get("models") or [])}
check("models keys", sorted(mo), sorted(mc))
for name in sorted(set(mo) & set(mc)):
    check(f"model {name}", mo[name], mc[name])
check("status top keys", sorted(jo), sorted(jc))

# 2. /api/ctx/estimate matrix
files = sorted(f for f in os.listdir(MODELS_DIR) if f.endswith(".gguf"))
ctes = [512, 16384, 65536, 262144]
for f in files:
    for ctx in ctes:
        path = f"/api/ctx/estimate?model={urllib.parse.quote(f)}&ctx={ctx}"
        check(f"estimate {f} @{ctx}", req(a.oracle, path), req(a.cand, path))

# 3. error / validation cases
cases = [
    "/api/ctx/estimate",
    "/api/ctx/estimate?model=nope.gguf&ctx=16384",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=0",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=100",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=-5",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=1048576",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=abc",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=16384.5",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=16384.0",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=16_384",
    "/api/ctx/estimate?model=" + urllib.parse.quote(files[0]) + "&ctx=16384",
    "/api/ctx/estimate?model=../etc/passwd&ctx=16384",
    "/api/ctx/estimate?model=/etc/passwd&ctx=16384",
]
for path in cases:
    check(f"error {path[:90]}", req(a.oracle, path), req(a.cand, path))

# 4. host guard still applies to the new route
c = http.client.HTTPConnection("127.0.0.1", a.cand, timeout=15)
c.request("GET", "/api/ctx/estimate?model=x&ctx=1", headers={"Host": "evil.example"})
r = c.getresponse()
b = r.read()
c.close()
check("host guard on ctx/estimate", (r.status, json.loads(b)), (403, {"detail": "forbidden host"}))

print(f"\n== {ok} passed, {fail} failed ==")
sys.exit(1 if fail else 0)
