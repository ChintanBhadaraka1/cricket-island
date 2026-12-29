#!/bin/bash
# Installs the .deb, tries the island on a virtual screen and removes it again, then tries the AppImage.
# Usage: test/linux.sh <.deb> <.AppImage>. Needs xvfb, xdotool, openbox and dbus.
set -eu
deb=$(realpath "$1"); image=$(realpath "$2"); [ -n "${CI:-}" ] || { echo 'This installs a package, so it only runs on GitHub.'; exit 1; }
# First version 1, made with Electron, and then the new one over it
curl -fsSL --retry 3 -o /tmp/version1.deb https://github.com/ChintanBhadaraka1/cricket-island/releases/download/v1.2.0/Cricket-Island-Linux.deb
sudo apt-get install -y /tmp/version1.deb >/dev/null; [ -d '/opt/Cricket Island' ]
sudo apt-get install -y "$deb" >/dev/null
[ "$(readlink -f /usr/bin/cricket-island)" = /usr/lib/cricket-island/cricket-island ] || { echo 'FAILED: the command still starts version 1'; exit 1; }
[ ! -e '/opt/Cricket Island' ] || { echo 'FAILED: version 1 is still there'; exit 1; }
echo '::notice::The update from version 1.2.0 works'
export ISLAND_PROFILE; ISLAND_PROFILE=$(mktemp -d)
cat > "$ISLAND_PROFILE/try.sh" <<'T'
set -eu
check() { if eval "$2"; then echo "ok: $1"; else echo "FAILED: $1"; kill $p 2>/dev/null; exit 1; fi; }
size() { eval "$(xdotool getwindowgeometry --shell "$(xdotool search --name '^Cricket Island$' | tail -1)")"; }
visible() { xdotool search --onlyvisible --name '^Cricket Island$' >/dev/null 2>&1; }
openbox >/dev/null 2>&1 & sleep 1
xdotool mousemove 100 600
cricket-island --demo & p=$!
sleep 3; check 'the island opens' visible
size; check 'it is in the middle at the top' '[ $((X + WIDTH / 2)) = 640 ] && [ $Y -lt 0 ]'
echo "RAM: $(( $(sed -n 's/VmRSS:[^0-9]*\([0-9]*\).*/\1/p' /proc/$p/status) / 1024 )) MB"
xdotool mousemove 640 25; sleep 1.5; size; check 'pointing at it opens the card' '[ $HEIGHT -gt 300 ]'
xdotool mousemove 100 600; sleep 1.5; size; check 'it shrinks when the pointer leaves' '[ $HEIGHT -lt 200 ]'
xdotool key ctrl+alt+i; sleep 1; check 'Ctrl+Alt+I hides it' '! visible'
cricket-island; sleep 1; check 'opening it again brings it back' visible
xdotool key ctrl+alt+p; sleep 1.5
a=$(cut -d' ' -f14 /proc/$p/stat); sleep 5; b=$(cut -d' ' -f14 /proc/$p/stat)
check 'it does nothing while nothing changes' "[ $((b - a)) -le 3 ]"
kill $p; wait $p; check 'it quits cleanly and saves its settings' '[ -f "$ISLAND_PROFILE/island.json" ]'
T
xvfb-run -a -s '-screen 0 1280x720x24' dbus-run-session bash "$ISLAND_PROFILE/try.sh"
sudo apt-get remove -y cricket-island >/dev/null
[ ! -e /usr/bin/cricket-island ] && echo 'ok: it is removed again'

# The AppImage, mounted as on a desktop, and unpacked as on a system without FUSE
cat > "$ISLAND_PROFILE/image.sh" <<'T'
set -eu
visible() { xdotool search --onlyvisible --name '^Cricket Island$' >/dev/null 2>&1; }
openbox >/dev/null 2>&1 & sleep 1
"$1" --demo & p=$!
for _ in $(seq 20); do sleep 0.5; visible && break; done
if visible; then echo "ok: the AppImage opens $2"; else echo "FAILED: the AppImage opens $2"; kill $p 2>/dev/null; exit 1; fi
pkill -x AppRun || kill $p; wait $p || true
T
xvfb-run -a -s '-screen 0 1280x720x24' dbus-run-session bash "$ISLAND_PROFILE/image.sh" "$image" 'without installing'
APPIMAGE_EXTRACT_AND_RUN=1 xvfb-run -a -s '-screen 0 1280x720x24' dbus-run-session bash "$ISLAND_PROFILE/image.sh" "$image" 'without FUSE'
