#!/usr/bin/env bash
# Checks the built Linux files on a clean PC: install, start, remove. GitHub runs this for every pull request and release.
set -euo pipefail
[ -n "${CI:-}" ] || { echo 'This installs and removes the real app, so it only runs on GitHub.'; exit 1; }
cd "$(dirname "$0")/../dist"
check() { local what=$1; shift; if "$@"; then echo "ok: $what"; else echo "FAILED: $what"; exit 1; fi; }
no() { ! "$@"; }
opens() {
  "$@" --remote-debugging-port=9333 > start.log 2>&1 &
  for _ in $(seq 60); do curl -s http://127.0.0.1:9333/json | grep -q '"title": "Cricket Island"' && return 0; sleep .5; done
  cat start.log; return 1
}
sandboxed() { no pgrep -af 'cricket-island.*--no-sandbox'; }
stop() { pkill -f remote-debugging-port=9333 || true; sleep 2; }

sudo apt-get install -y -qq ./Cricket-Island-Linux.deb > /dev/null
check 'the .deb installs the app' test -x /usr/bin/cricket-island
check 'it is in the app menu' test -f /usr/share/applications/cricket-island.desktop
check 'the island opens' opens cricket-island
check 'it runs with its sandbox on' sandboxed
stop
sudo apt-get remove -y -qq cricket-island > /dev/null
check 'removing it deletes the app' no test -e '/opt/Cricket Island/cricket-island'
check 'removing it deletes the menu entry' no test -e /usr/share/applications/cricket-island.desktop

chmod +x Cricket-Island-Linux.AppImage
check 'the AppImage opens without installing' opens ./Cricket-Island-Linux.AppImage
stop
