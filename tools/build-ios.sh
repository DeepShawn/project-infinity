#!/usr/bin/env bash
# Compiles the engine for the iOS edition. Xcode runs this before it links; by hand it is
# `PLATFORM_NAME=iphonesimulator tools/build-ios.sh`.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
platform=${PLATFORM_NAME:-iphonesimulator}
case $platform in
  iphoneos) target=aarch64-apple-ios ;;
  iphonesimulator) target=aarch64-apple-ios-sim ;;
  *) echo "unknown platform $platform" >&2; exit 1 ;;
esac
profile=${PROFILE:-release}
# Xcode sets variables for its own compiler that would mislead the build scripts of crates, which
# are compiled for the Mac itself.
env -u SDKROOT -u LIBRARY_PATH IPHONEOS_DEPLOYMENT_TARGET=15.0 \
  cargo rustc --locked -p inf-native --lib --crate-type staticlib --profile "$profile" --target "$target"
out=platforms/ios/build/engine/$platform
mkdir -p "$out"
cp "target/$target/${profile/dev/debug}/libinfinity.a" "$out/"
ls -l "$out"
