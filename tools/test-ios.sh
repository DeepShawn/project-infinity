#!/usr/bin/env bash
# Runs the iOS edition in a simulator: the self-test inside the app, and a picture of its window.
#   tools/test-ios.sh Infinity.app proof
set -euo pipefail
app=$1; out=$2; id=io.github.deepshawn.infinity
mkdir -p "$out"
phone=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
all = [(r, d) for r, l in json.load(sys.stdin)["devices"].items() if "iOS" in r for d in l if d["name"].startswith("iPhone")]
all.sort(key=lambda x: [int(n) for n in x[0].rsplit(".iOS-", 1)[1].split("-")])
print(all[-1][1]["udid"]); print(all[-1][0], all[-1][1]["name"], file=sys.stderr)')
xcrun simctl boot "$phone" || true
xcrun simctl bootstatus "$phone" -b >/dev/null
xcrun simctl install "$phone" "$app"
# The log of the app comes through its console.
xcrun simctl launch --console-pty --terminate-running-process "$phone" "$id" --selftest >"$out/console.txt" 2>&1 &
game=$!
for _ in $(seq 240); do grep -qE "SELFTEST|程序中断" "$out/console.txt" && break; kill -0 $game 2>/dev/null || break; sleep 2; done
sleep 3
xcrun simctl io "$phone" screenshot "$out/title.png"
folder=$(xcrun simctl get_app_container "$phone" "$id" data)
cp -r "$folder/Library/Application Support/Infinity/selftest" "$out/" || true
xcrun simctl spawn "$phone" launchctl list | grep -q "$id" || { echo "the game is gone"; tail -40 "$out/console.txt"; exit 1; }
cut -c1-260 "$out/console.txt" | tail -60
xcrun simctl shutdown "$phone" || true
grep -q "SELFTEST PASSED" "$out/console.txt"
