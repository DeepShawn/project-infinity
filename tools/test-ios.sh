#!/usr/bin/env bash
# Runs the iOS edition in a simulator: the self-test inside the app, and a picture of its window.
#   tools/test-ios.sh Infinity.app proof
set -euo pipefail
app=$1; out=$2; id=io.github.deepshawn.infinity
mkdir -p "$out"
# A hung simulator service must not consume the entire job, including
# the allotted time for collecting diagnostics. macOS ships no GNU timeout.
sim() {
    printf '%s simctl %s\n' "$(date -u +%FT%TZ)" "$2" | tee -a "$out/stages.txt" >&2
    python3 -c '
import subprocess, sys
try:
    result = subprocess.run(["xcrun", "simctl", *sys.argv[2:]], timeout=int(sys.argv[1]))
except subprocess.TimeoutExpired:
    print("simctl " + sys.argv[2] + " timed out after " + sys.argv[1] + " s", file=sys.stderr)
    sys.exit(124)
sys.exit(result.returncode)
' "$@"
}
phone=$(sim 60 list devices available -j | python3 -c '
import json, sys
all = [(r, d) for r, l in json.load(sys.stdin)["devices"].items() if "iOS" in r for d in l if d["name"].startswith("iPhone")]
all.sort(key=lambda x: [int(n) for n in x[0].rsplit(".iOS-", 1)[1].split("-")])
print(all[-1][1]["udid"]); print(all[-1][0], all[-1][1]["name"], file=sys.stderr)')
cleanup() {
    code=$?
    if [[ $code -ne 0 ]]; then
        # Keep launch/termination evidence even if the console disappeared.
        sim 90 spawn "$phone" log show --last 12m --style compact --predicate 'process == "Infinity" OR (eventMessage CONTAINS "io.github.deepshawn.infinity")' >"$out/system.txt" 2>&1 || true
        find "$HOME/Library/Logs/DiagnosticReports" -maxdepth 1 -name 'Infinity*.ips' -exec cp {} "$out/" \; || true
    fi
    sim 60 shutdown "$phone" || true
    if [[ -n ${game:-} ]]; then
        kill "$game" 2>/dev/null || true
    fi
}
trap cleanup EXIT
sim 300 bootstatus "$phone" -b >"$out/boot.txt"
# CoreSimulator can finish installing after its client times out. Accept
# this case only if the installed version and executable bytes match.
if sim 90 install "$phone" "$app"; then
    :
else
    code=$?
    [[ $code -eq 124 ]] || exit "$code"
    printf '%s install timed out, checking installed code\n' "$(date -u +%FT%TZ)" | tee -a "$out/stages.txt" >&2
    installed=$(sim 60 get_app_container "$phone" "$id" app)
    python3 -c '
import json, sys
from pathlib import Path
from tools.ios_check import installation
print(json.dumps(installation(Path(sys.argv[1]), Path(sys.argv[2])), indent=2))
' "$app" "$installed" > "$out/installed.json"
fi
# Resolve the fresh installation's container before the app competes with
# CoreSimulator for the machine. Never copy artifacts from a previous test.
folder=$(sim 45 get_app_container "$phone" "$id" data)
test -d "$folder" && test ! -e "$folder/Library/Application Support/Infinity/selftest" || exit 1
test ! -e "$out/title.png" && test ! -e "$out/selftest" || exit 1
# The log of the app comes through its console.
printf '%s simctl launch\n' "$(date -u +%FT%TZ)" | tee -a "$out/stages.txt"
xcrun simctl launch --console-pty --terminate-running-process "$phone" "$id" --selftest >"$out/console.txt" 2>&1 &
game=$!
for _ in $(seq 240); do
    grep -qE 'PROBE after selftest|SELFTEST FAILED|程序中断' "$out/console.txt" && break
    kill -0 "$game" 2>/dev/null || break
    sleep 2
done
sleep 3
if [[ -d "$folder/Library/Application Support/Infinity/selftest" ]]; then
    cp -r "$folder/Library/Application Support/Infinity/selftest" "$out/"
fi
# On a busy host either simctl client can time out after emitting its
# result. Keep that fact in the report. A partial result still fails below.
record_timeout() {
    if [[ "$1" != 124 ]]; then return "$1"; fi
    printf '%s %s timed out, validating actual output\n' "$(date -u +%FT%TZ)" "$2" | tee -a "$out/stages.txt" >&2
}
sim 45 io "$phone" screenshot "$out/title.png" || record_timeout "$?" screenshot
if ! python3 -c 'from pathlib import Path; from tools.ios_check import screen; import sys; screen(Path(sys.argv[1]).read_bytes())' "$out/title.png"; then
    # Some hosts exit the client before the PNG has been written. Keep the
    # first bytes for diagnosis and make a new request while the app is live.
    if [[ -e "$out/title.png" ]]; then mv "$out/title.png" "$out/partial.png"; fi
    kill -0 "$game"
    sim 45 io "$phone" screenshot "$out/title.png" || record_timeout "$?" screenshot-retry
fi
sim 45 spawn "$phone" launchctl list >"$out/processes.txt" || record_timeout "$?" launchctl
cut -c1-260 "$out/console.txt" | tail -60
kill -0 "$game"
python3 tools/ios_check.py "$out" | tee "$out/window.json"
# Start the same application in a second process without Metal. The standard
# run above retains its own console, process list, screenshot and self-test.
mkdir "$out/paper"
first=$game
printf '%s simctl launch paper\n' "$(date -u +%FT%TZ)" | tee -a "$out/stages.txt"
SIMCTL_CHILD_INFINITY_GPU=paper SIMCTL_CHILD_INFINITY_SURVEY=1 \
    xcrun simctl launch --console-pty --terminate-running-process "$phone" "$id" >"$out/paper/console.txt" 2>&1 &
game=$!
for _ in $(seq 90); do
    grep -qE 'PROBE paper |程序中断' "$out/paper/console.txt" && break
    kill -0 "$game" 2>/dev/null || break
    sleep 1
done
kill "$first" 2>/dev/null || true
wait "$first" 2>/dev/null || true
kill -0 "$game"
grep -q 'PROBE paper ' "$out/paper/console.txt"
sim 45 io "$phone" screenshot "$out/paper/title.png" || record_timeout "$?" screenshot-paper
sim 45 spawn "$phone" launchctl list >"$out/paper/processes.txt" || record_timeout "$?" launchctl-paper
kill -0 "$game"
python3 tools/paper_check.py ios "$out/paper" | tee "$out/paper.json"
