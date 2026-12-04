#!/bin/bash
# Keep the opencode AND Vibe configs pointed at the Windows host.
# In NAT mode the WSL gateway IP changes across reboots; this rewrites the
# baseURL/api_base of the llamacpp (8081) and geniex-npu (18181) endpoints
# in the opencode config, ~/.vibe/config.toml, and any project-level
# .vibe/config.toml that references them (so local models like devstral
# keep working from every folder).
GW=$(ip route show default | awk '{print $3}')
[ -z "$GW" ] && exit 1

patch_file () {
    local f="$1"
    [ -f "$f" ] || return 0
    if grep -qE "http://[0-9.]+:(8081|18181)/v1" "$f" && ! grep -qF "http://$GW:8081/v1" "$f"; then
        sed -i -E "s|http://[0-9.]+:(8081\|18181)/v1|http://$GW:\1/v1|g" "$f"
        echo "patched $f -> $GW:8081 + $GW:18181"
    fi
}

CFG="${OPENCODE_CONFIG:-$HOME/.config/opencode/opencode.jsonc}"
[ -f "$CFG" ] || echo "no opencode config at $CFG (install opencode first)"
patch_file "$CFG"
patch_file "$HOME/.vibe/config.toml"

# project-level Vibe configs that reference the gateway ports (if any)
while IFS= read -r f; do
    patch_file "$f"
done < <(find "$HOME" -maxdepth 4 \
             \( -name node_modules -o -name .git -o -name .cache \) -prune -o \
             -path "*/.vibe/config.toml" -not -path "$HOME/.vibe/*" -type f -print 2>/dev/null)