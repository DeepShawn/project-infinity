#!/usr/bin/env bash
# Runs the Android edition in an emulator: the self-test inside the app, then a few touches.
#   tools/test-android.sh app-x86_64-debug.apk proof
set -euo pipefail
apk=$1; out=$2; api=${API:-34}
app=io.github.deepshawn.infinity.debug
image="system-images;android-$api;google_apis;x86_64"
mkdir -p "$out"
# The tool that makes a device and the one that runs it do not agree on where devices live.
export ANDROID_AVD_HOME=${ANDROID_AVD_HOME:-$HOME/.android/avd}
mkdir -p "$ANDROID_AVD_HOME"
sdk=$ANDROID_HOME/cmdline-tools/latest/bin
yes 2>/dev/null | "$sdk/sdkmanager" --licenses >/dev/null || true
"$sdk/sdkmanager" --install platform-tools emulator "$image" >/dev/null
echo no | "$sdk/avdmanager" --silent create avd --name infinity --package "$image" --device pixel_6 --force
"$ANDROID_HOME/emulator/emulator" -avd infinity -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect -memory 4096 -cores "$(nproc)" >"$out/emulator.txt" 2>&1 &
adb=$ANDROID_HOME/platform-tools/adb
timeout 240 "$adb" wait-for-device || { cat "$out/emulator.txt"; exit 1; }
for _ in $(seq 180); do [ "$("$adb" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break; sleep 2; done
"$adb" shell settings put global window_animation_scale 0
"$adb" shell settings put secure immersive_mode_confirmations confirmed
"$adb" install -r "$apk"
"$adb" logcat -c
"$adb" logcat -v brief RustStdoutStderr:V AndroidRuntime:E DEBUG:F ActivityManager:W '*:S' >"$out/logcat.txt" &
"$adb" shell am start -W -n "$app/io.github.deepshawn.infinity.Game" --ez selftest true
for _ in $(seq 150); do grep -qE "SELFTEST|FATAL|Fatal signal" "$out/logcat.txt" && break; sleep 2; done
# Waits until so many pictures have been drawn. Without a graphics chip that takes a while.
frames() { for _ in $(seq "$2"); do grep -q "第 $1 帧" "$out/logcat.txt" && return; sleep 1; done; echo "fewer than $1 pictures"; }
shot() { "$adb" exec-out screencap -p >"$out/$1.png"; }
frames 128 150; shot title
size=$("$adb" shell wm size | tr -d '\r' | awk -F'[ x]' '{ print $(NF-1), $NF }'); read -r w h <<<"$size"
# The first word of the title screen leads to the universe.
"$adb" shell input tap $((w / 2)) $((h * 74 / 100)); sleep 20; shot touched
"$adb" shell settings put system accelerometer_rotation 0; "$adb" shell settings put system user_rotation 1; sleep 20; shot sideways
"$adb" shell input keyevent KEYCODE_HOME; sleep 3
"$adb" shell am start -W -n "$app/io.github.deepshawn.infinity.Game" >/dev/null; sleep 20; shot back
"$adb" exec-out run-as "$app" tar c -C files selftest >"$out/selftest.tar" && tar x -C "$out" -f "$out/selftest.tar" && rm "$out/selftest.tar"
"$adb" shell pidof "$app" >/dev/null || { echo "the game is gone"; cut -c1-300 "$out/logcat.txt" | tail -40; exit 1; }
"$adb" emu kill >/dev/null 2>&1 || true
cut -c1-260 "$out/logcat.txt" | tail -80
grep -q "SELFTEST PASSED" "$out/logcat.txt"
