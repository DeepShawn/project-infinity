#!/usr/bin/env bash
# Standalone Linux checks for the portable parts of both mobile bridges.
set -euo pipefail
cd "$(dirname "$0")/.."
# Both Rust bridges and their dependencies must agree with the game.
python3 - <<'PY'
from pathlib import Path
import tomllib
def dependencies(path):
    packages = tomllib.loads(Path(path).read_text())["package"]
    return {(p["name"], p["version"], p["checksum"]) for p in packages if "checksum" in p}
delta = dependencies("tests/providers/Cargo.lock") - dependencies("Cargo.lock")
if delta:
    raise ValueError(f"Document reader dependencies differ from the game: {sorted(delta)}")
PY
args=(--manifest-path tests/providers/Cargo.toml --locked --target-dir "${CARGO_TARGET_DIR:-target}/check-providers")
cargo clippy "${args[@]}" -- -D warnings
cargo build "${args[@]}"
lib=$(realpath "${CARGO_TARGET_DIR:-target}/check-providers/debug")
src=$PWD/tests/providers
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
cd "$dir"
javac -encoding UTF-8 -d . "$src/EngineCheck.java"
java -Xcheck:jni -Xmx16m -cp . io.github.deepshawn.infinity.EngineCheck "$lib/libproviders.so"
cc -std=c11 -Wall -Wextra -Werror "$src/coordinate.c" -L"$lib" -Wl,-rpath,"$lib" -lproviders -o coordinate
./coordinate
