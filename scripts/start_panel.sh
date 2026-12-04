#!/bin/bash
# llmnpu Panel — one-page control for the whole local AI stack.
# Serves the panel on 127.0.0.1:8188 (toolbar + embedded Open WebUI).
ROOT="${LLMNPU_ROOT:-$HOME/llmnpu}"
VENV="${LLMNPU_VENV:-$HOME/openwebui-venv}"

pkill -f "panel[.]py" 2>/dev/null
sleep 1
mkdir -p "$ROOT/logs"
(setsid nohup "$VENV/bin/python" "$ROOT/panel/panel.py" > "$ROOT/logs/panel.log" 2>&1 &)
sleep 3
curl -s -o /dev/null --max-time 4 -w "panel: %{http_code}\n" http://127.0.0.1:8188/ || echo "panel: FAILED"

# NPU decision lane for the mail judge (:18182, GenieX d1). Started through the
# panel so the launch is owned by a persistent process (transient shells die).
curl -s --max-time 5 -X POST -H "X-LLMNPU: 1" \
     http://127.0.0.1:8188/api/decide/start >/dev/null 2>&1 || true

# Mail assistant dashboard (:8090) + gateway (:8080) ride along with the panel,
# so the Mail tab is live whenever this stack is launched manually. Nothing is
# registered to run at boot — this only happens when you start the panel.
if [ -x "$HOME/mail-assistant/mailctl.sh" ]; then
    echo
    bash "$HOME/mail-assistant/mailctl.sh" start
fi