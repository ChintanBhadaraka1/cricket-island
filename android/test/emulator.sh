#!/bin/bash
# Tries the APK on a running emulator. Usage: test/emulator.sh <file.apk> <folder for pictures>
set -uo pipefail
apk=$1; out=$2; app=local.cricket.island; mkdir -p "$out"
adb() { timeout 60 "$(type -P adb)" "$@"; }
say() { echo "::notice::$*"; }
fail() {
  echo "::error::FAILED: $* | $(adb logcat -d -s CricketIsland:V AndroidRuntime:E DEBUG:F libc:F | tail -25 | cut -c1-220 | tr '\n' '~')"
  exit 1
}
check() { local what=$1; shift; if "$@"; then echo "ok: $what"; else fail "$what"; fi; }
until_ok() { for _ in $(seq 40); do "$@" && return 0; sleep 0.5; done; return 1; }
# "left top right bottom" of the floating window
frame() { adb shell dumpsys window windows | awk '/Window #.*Cricket Island/{on=1} on && /frame=/{print; exit}' | sed -E 's/.* frame=\[([0-9-]+),([0-9-]+)\]\[([0-9-]+),([0-9-]+)\].*/\1 \2 \3 \4/'; }
tall() { read -r _ t _ b <<< "$(frame)"; [ -n "${b:-}" ] && [ $((b - t)) -ge "$1" ] && [ $((b - t)) -le "$2" ]; }
picture() { adb exec-out screencap -p > "$out/$1.png"; }
mid() { read -r l t r b <<< "$(frame)"; echo "$(((l + r) / 2)) $(((t + b) / 2))"; }

adb install -r "$apk" >/dev/null || fail "install"
adb shell appops set $app SYSTEM_ALERT_WINDOW allow
[ "$(adb shell getprop ro.build.version.sdk | tr -d '\r')" -ge 33 ] && adb shell pm grant $app android.permission.POST_NOTIFICATIONS
adb logcat -c
adb shell am start -W -n $app/.StartActivity --ez demo true >/dev/null
d=$(adb shell wm density | grep -oE '[0-9]+' | tail -1)
check "the pill floats on the screen" until_ok tall $((d * 30 / 160)) $((d * 60 / 160))
sleep 2; picture pill; echo "window: $(frame)"
check "it runs as a foreground service" sh -c "adb shell dumpsys activity services $app | grep -q 'isForeground=true'"
check "the notification shows the score" until_ok sh -c "adb shell dumpsys notification --noredact | grep -E 'android.title=.*[0-9]+/[0-9]+' >/dev/null"
if [ "$(adb shell getprop ro.build.version.sdk | tr -d '\r')" -ge 36 ]; then
  say "Notification: $(adb shell dumpsys notification --noredact | grep -A3 "NotificationRecord.*$app" | grep -oE 'flags=[A-Z_|]+' | tr '\n' ' '); $(adb logcat -d -s CricketIsland:I | grep 'Live Updates' | tail -1 | cut -c1-160)"
  say "Permission: $(adb shell dumpsys package $app | grep -i PROMOTED | tr -s ' ' | tr '\n' ' ')"
  # Only the person can turn it on, so without that the test can't go further.
  if adb logcat -d -s CricketIsland:I | grep -q "Live Updates allowed: true"; then
    check "the score is a Live Update" sh -c "adb shell dumpsys notification --noredact | grep -q PROMOTED_ONGOING"
  fi
fi
adb shell input tap $(mid)
check "a tap opens the scorecard" until_ok tall $((d * 250 / 160)) $((d * 460 / 160))
sleep 1; picture card
s=$(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1)
adb shell input tap $((${s%x*} / 2)) $((${s#*x} * 8 / 10))
check "a tap beside it closes the card" until_ok tall $((d * 30 / 160)) $((d * 110 / 160))
pid=$(adb shell pidof $app:island | tr -d '\r')
say "RAM of the island: $(adb shell dumpsys meminfo $pid | awk '/TOTAL PSS:/{printf "%.0f MB", $3 / 1024}' | head -1)"
adb shell settings put system user_rotation 1; adb shell settings put system accelerometer_rotation 0; sleep 3; picture turned
check "it survives turning the phone" until_ok tall $((d * 20 / 160)) $((d * 110 / 160))
adb shell settings put system user_rotation 0; sleep 2
adb shell am start-foreground-service -n $app/.IslandService >/dev/null 2>&1
adb shell input keyevent KEYCODE_SLEEP; sleep 2
a=$(adb shell cat /proc/$pid/stat | awk '{print $14 + $15}'); sleep 10; b=$(adb shell cat /proc/$pid/stat | awk '{print $14 + $15}')
say "CPU with the screen off: $((b - a)) ticks of 10 ms in 10 seconds"
check "it rests while the screen is off" [ $((b - a)) -lt 5 ]
adb shell input keyevent KEYCODE_WAKEUP; sleep 2
check "it is still there afterwards" [ "$(adb shell pidof $app:island | tr -d '\r')" = "$pid" ]
adb logcat -d | grep -qE "FATAL EXCEPTION|Fatal signal.*island" && fail "a crash"
adb uninstall $app >/dev/null
say "The Android checks passed on Android $(adb shell getprop ro.build.version.release)"
