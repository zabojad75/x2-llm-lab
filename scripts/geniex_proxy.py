#!/usr/bin/env python3
"""Normalizing proxy in front of the GenieX NPU server (:18181).

Problem: geniex applies the model's Jinja chat template, which raises
"conversation roles must alternate user and assistant" when a client
(OpenCode, ...) sends consecutive messages of the same role.

Fix: this proxy rewrites /v1/chat/completions bodies so that, after the
optional leading system message(s), user and assistant messages strictly
alternate (consecutive same-role messages are merged). Tool calls/results
are passed through untouched. All other paths (e.g. GET /v1/models) are
proxied as-is.

Run:  python3 geniex_proxy.py [listen_port] [upstream_port]
Point clients at http://<this-host>:<listen_port>/v1
"""
import json
import socket
import sys
import urllib.request
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler

LISTEN_PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 18182
UPSTREAM_PORT = int(sys.argv[2]) if len(sys.argv) > 2 else 18181


def host_ip():
    """Windows host address inside WSL2 NAT (geniex runs there)."""
    try:
        with open("/proc/net/route") as fh:
            for line in fh.readlines()[1:]:
                parts = line.split()
                if len(parts) > 2 and parts[1] == "00000000":
                    return ".".join(str(b) for b in reversed(bytes.fromhex(parts[2])))
    except OSError:
        pass
    return "127.0.0.1"


UPSTREAM = f"http://{host_ip()}:{UPSTREAM_PORT}"


def normalize_messages(messages):
    """Merge leading system messages, then merge consecutive user/assistant
    messages so roles alternate. Tool messages are left alone."""
    out = []
    for m in messages:
        role = m.get("role", "user")
        if role == "system" and not out:
            out.append({"role": "system", "content": m.get("content", "")})
            continue
        if out and out[-1]["role"] == "system" and role == "system":
            out[-1]["content"] += "\n\n" + (m.get("content") or "")
            continue
        if role in ("user", "assistant") and out and out[-1]["role"] == role \
                and "tool_calls" not in m and "tool_calls" not in out[-1]:
            prev = out[-1]
            pc = prev.get("content") or ""
            mc = m.get("content") or ""
            prev["content"] = (pc + "\n\n" + mc).strip() if pc or mc else ""
            continue
        out.append(m)
    return out


class Handler(BaseHTTPRequestHandler):
    def _proxy(self, body=None):
        url = UPSTREAM + self.path
        headers = {"Content-Type": "application/json"}
        req = urllib.request.Request(url, data=body, headers=headers,
                                     method=self.command)
        try:
            with urllib.request.urlopen(req, timeout=600) as resp:
                data, code, ctype = resp.read(), resp.status, resp.headers.get("Content-Type", "application/json")
        except urllib.error.HTTPError as exc:
            data, code, ctype = exc.read(), exc.code, exc.headers.get("Content-Type", "application/json")
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self._proxy()

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        raw = self.rfile.read(length) if length else None
        if self.path.startswith("/v1/chat/completions") and raw:
            try:
                payload = json.loads(raw)
                if isinstance(payload.get("messages"), list):
                    payload["messages"] = normalize_messages(payload["messages"])
                raw = json.dumps(payload).encode()
            except (ValueError, KeyError):
                pass  # forward unchanged; upstream will report its own error
        self._proxy(raw)

    def log_message(self, *a):
        pass


if __name__ == "__main__":
    print(f"geniex proxy :{LISTEN_PORT} -> {UPSTREAM}")
    ThreadingHTTPServer(("0.0.0.0", LISTEN_PORT), Handler).serve_forever()
