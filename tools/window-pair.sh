#!/usr/bin/env bash
# Keep two independent timed X11 sessions within the fixed Linux job budget.
# Each harness creates a private profile and validates its own screenshots.
set -euo pipefail
if [[ $# -ne 4 || ! -x $1 || ! $3 =~ ^[a-z]+$ || ! $4 =~ ^[a-z]+$ || $3 == "$4" ]]; then
    echo 'Usage: bash tools/window-pair.sh BINARY PROOF FIRST SECOND' >&2
    exit 2
fi
binary=$1 proof=$2
for route in "$3" "$4"; do
    test -r "tools/${route}_check.py"
    test ! -e "$proof/$route"
done
mkdir -p "$proof"
cache=$(mktemp -d)
trap 'rm -rf -- "$cache"' EXIT
run_route() {
    local route=$1 display=$2
    local private="$cache/$route"
    mkdir -m 700 "$private"
    XDG_RUNTIME_DIR="$private" MESA_SHADER_CACHE_DIR="$private" LP_NUM_THREADS=2 \
        xvfb-run -a -n "$display" -s "-screen 0 1280x800x24" \
        python3 "tools/${route}_check.py" "$binary" "$proof/$route"
}
run_route "$3" 151 &
first=$!
run_route "$4" 251 &
second=$!
# Always collect both results. A successful second route cannot mask the first.
failed=0
if ! wait "$first"; then
    echo "Failed window route: $3" >&2
    failed=1
fi
if ! wait "$second"; then
    echo "Failed window route: $4" >&2
    failed=1
fi
exit "$failed"
