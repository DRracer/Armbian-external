#!/bin/sh
# apt updates OpenCode: no self-update.
export OPENCODE_DISABLE_AUTOUPDATE=1
# First run of this user: no shared background server (about 370 MB of RAM).
# Undo: opencode service unset disabled
dir="${XDG_CONFIG_HOME:-$HOME/.config}/opencode"
if [ -n "$HOME" ] && [ ! -e "$dir/service.json" ]; then
	(umask 077 && mkdir -p "$dir" && printf '{"disabled": true}\n' > "$dir/service.json") 2> /dev/null
fi
exec /usr/lib/opencode/opencode "$@"
