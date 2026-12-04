#!/bin/bash
# Start Open WebUI (offline-capable chat UI) -> llama-server (Adreno GPU) + GenieX NPU
# NAT mode: WSL reaches Windows ONLY via the gateway IP (never localhost).
# Paths auto-detect; override with LLMNPU_ROOT / LLMNPU_VENV if non-standard.
ROOT="${LLMNPU_ROOT:-$HOME/llmnpu}"
VENV="${LLMNPU_VENV:-$HOME/openwebui-venv}"
DATA_DIR="${LLMNPU_DATA:-$HOME/openwebui-data}"

HOSTIP=$(ip route show default 2>/dev/null | awk '{print $3}')
if [ -z "$HOSTIP" ]; then
    echo "ERROR: no default route / gateway found"; exit 1
fi
BASE="http://127.0.0.1:8080/v1"   # single door: the mail-assistant gateway routes
export OPENAI_API_BASE_URL="$BASE"
export OPENAI_API_KEY="sk-dummy"
export WEBUI_AUTH=True
export ENABLE_WEB_SEARCH=True
export WEB_SEARCH_ENGINE=duckduckgo
export WEB_LOADER_ENGINE=safe_web
export DATA_DIR="$DATA_DIR"
mkdir -p "$DATA_DIR" "$ROOT/logs"

# Self-heal: patch persisted DB connections to the gateway. The gateway IP
# changes across reboots and Open WebUI persists connections in its sqlite DB,
# so every start re-points them at the single router (:8080), which forwards
# NPU-first and enforces one GPU model / one GPU task at a time.
python3 - << PYEOF
import sqlite3, json, re
db_path = "$DATA_DIR/webui.db"
try:
    db = sqlite3.connect(db_path)
    key = 'openai.api_base_urls'
    row = db.execute('SELECT value FROM config WHERE key=?', (key,)).fetchone()
    if row:
        urls = json.loads(row[0])
        patched = []
        for u in urls:
            target = 'http://127.0.0.1:8080/v1' if re.match(
                r'http://[^:/]+:(8080|8081|18181)/v1', u) else u
            if target not in patched:
                patched.append(target)
        if patched != urls:
            db.execute('UPDATE config SET value=? WHERE key=?', (json.dumps(patched), key))
            db.commit()
            print(f'webui DB connections -> {patched}')
except Exception as e:
    print('DB patch skipped:', e)
PYEOF

# Open WebUI writes .webui_secret_key to the CWD; pin both so it never
# depends on where this script was launched from (e.g. C:\Windows via wsl -e)
export WEBUI_SECRET_FILE="$HOME/.webui_secret_key"
cd "$HOME"
(setsid nohup "$VENV/bin/open-webui" serve --port 3000 >> "$ROOT/logs/openwebui.log" 2>&1 &)
# Keep the WSL session alive briefly so setsid can fully detach before a
# one-shot `wsl -e` exits — otherwise the session kills the child.
sleep 3
echo "Open WebUI starting on http://localhost:3000 (via gateway :8080)"