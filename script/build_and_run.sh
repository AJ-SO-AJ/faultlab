#!/usr/bin/env bash
set -euo pipefail

mode="${1:-run}"
case "$mode" in
  run|--debug|--logs|--telemetry|--verify) ;;
  *) echo "Usage: $0 [--debug|--logs|--telemetry|--verify]" >&2; exit 2 ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/desktop}"
app="$CARGO_TARGET_DIR/debug/bundle/macos/FaultLab.app"
binary="$app/Contents/MacOS/faultlab"
cd "$root/apps/desktop"

if [[ ! -d node_modules ]]; then
  npm ci
fi
pkill -f "^$binary$" 2>/dev/null || true
npm run tauri -- build --debug --bundles app -- --locked

case "$mode" in
  --debug) exec lldb -- "$binary" ;;
  --logs|--telemetry)
    /usr/bin/open -n "$app"
    exec /usr/bin/log stream --info --style compact --predicate 'process == "faultlab"'
    ;;
  --verify)
    /usr/bin/open -n "$app"
    for attempt in {1..10}; do
      if pgrep -f "^$binary$" >/dev/null; then exit 0; fi
      sleep 1
    done
    echo "The application process was not found after launch." >&2
    exit 1
    ;;
  run) /usr/bin/open -n "$app" ;;
esac
