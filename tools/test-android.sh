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
# Keep the lockscreen away from the virtual display during the GPU tests.
"$adb" shell svc power stayon true
actual=$("$adb" shell getprop ro.build.version.sdk | tr -d '\r')
[[ $actual == "$api" ]] || { echo "需要 Android API $api，实际为 $actual" >&2; exit 1; }
printf '%s\n' "$actual" > "$out/sdk.txt"
if [[ $api == 26 ]]; then
    # WindowManager's newer rotation commands don't exist on Android 8.
    "$adb" shell settings put system accelerometer_rotation 0
    "$adb" shell settings put system user_rotation 0
else
    "$adb" shell wm user-rotation lock 0
fi
if [[ -n ${INFINITY_PAIR_DIR:-} ]]; then
    app=$(python3 tools/android_pair.py install "$adb" "$INFINITY_PAIR_DIR" "$apk" "$out/pair.json")
else
    "$adb" install -r "$apk"
    app=$("$adb" shell pm list packages "$app" | python3 tools/android_pair.py installed)
fi
printf '%s\n' "$app" > "$out/package.txt"
# API 26 Google images can refuse clearing the system log. Read from
# the current tail and follow new events without deleting any log buffers.
"$adb" logcat -T 1 -v brief RustStdoutStderr:V AndroidRuntime:E DEBUG:F ActivityManager:W '*:S' >"$out/logcat.txt" &
logger=$!
collect() {
    local status=$?
    trap - EXIT
    if ((status != 0)); then
        timeout 10 "$adb" exec-out screencap -p >"$out/failure.png" || true
        timeout 10 "$adb" shell dumpsys activity lastanr >"$out/lastanr.txt" || true
        timeout 10 "$adb" shell dumpsys window displays >"$out/displays.txt" || true
        timeout 10 "$adb" shell dumpsys activity activities >"$out/activities.txt" || true
        timeout 10 "$adb" shell dumpsys power >"$out/power.txt" || true
        timeout 10 "$adb" shell dumpsys window windows >"$out/windows.txt" || true
    fi
    if [[ $api != 26 ]]; then
        timeout 15 "$adb" exec-out run-as "$app" tar c -C files selftest >"$out/selftest.tar" &&
            tar xf "$out/selftest.tar" -C "$out" && rm "$out/selftest.tar" || status=1
    fi
    kill "$logger" 2>/dev/null || status=1
    wait "$logger" 2>/dev/null || true
    cut -c1-260 "$out/logcat.txt" | tail -60
    # The second process has its own log so that PID checks stay strict.
    if ((status == 0)); then
        python3 tools/window_check.py android-log "$out" "$api" || status=1
    fi
    if [[ $status == 0 && $api == 26 ]]; then
        python3 tools/paper_check.py start-android "$out" "$adb" >"$out/paper.json" || status=1
    fi
    timeout 10 "$adb" emu kill >/dev/null 2>&1 || true
    exit "$status"
}
trap collect EXIT
if [[ $api == 26 ]]; then
    # Minimum SDK: create the Activity and exercise onResume/onPause,
    # including returning to the exact same puzzle after an OS task switch.
    python3 tools/window_check.py android-26 "$out" "$adb"
    test -s "$out/window.json"
    exit 0
fi
# Standalone instrumentation and a fresh, normal game window are separate
# processes. There must not be a restart during the window test.
timeout 900 "$adb" shell am instrument -w "$app/io.github.deepshawn.infinity.EngineCheck" | tee "$out/instrumentation.txt"
grep -q "SELFTEST PASSED" "$out/instrumentation.txt"
"$adb" shell am force-stop "$app"
python3 tools/window_check.py android "$out" "$adb"
test -s "$out/window.json"
