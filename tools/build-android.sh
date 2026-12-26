#!/usr/bin/env bash
# Builds the Android edition:
#   tools/build-android.sh engine [abi …]   compiles the engine for these processors
#   tools/build-android.sh debug|release    packs what has been compiled; compiles everything if nothing has
# Needs ANDROID_HOME with platform 36, build-tools 36 and, for the engine, NDK 29. A release is
# signed when INFINITY_KEYSTORE, INFINITY_KEYSTORE_PASSWORD, INFINITY_KEY_ALIAS and
# INFINITY_KEY_PASSWORD are set; otherwise its packages say "unsigned" in their names.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:?ANDROID_HOME must name the Android SDK}"
libs=$PWD/platforms/android/app/src/main/jniLibs

engine() {
  local ndk=${INFINITY_NDK:-$ANDROID_HOME/ndk/29.0.14206865} host=linux-x86_64 abi target clang name upper
  [ "$(uname -s)" = Darwin ] && host=darwin-x86_64
  local bin=$ndk/toolchains/llvm/prebuilt/$host/bin profile=${PROFILE:-release}
  for abi in "$@"; do
    case $abi in
      arm64-v8a) target=aarch64-linux-android; clang=aarch64-linux-android26-clang ;;
      armeabi-v7a) target=armv7-linux-androideabi; clang=armv7a-linux-androideabi26-clang ;;
      x86_64) target=x86_64-linux-android; clang=x86_64-linux-android26-clang ;;
      *) echo "unknown ABI $abi" >&2; exit 1 ;;
    esac
    name=${target//-/_}; upper=$(echo "$name" | tr '[:lower:]' '[:upper:]')
    env "CC_$name=$bin/$clang" "CXX_$name=$bin/$clang++" "AR_$name=$bin/llvm-ar" "CARGO_TARGET_${upper}_LINKER=$bin/$clang" \
      cargo rustc --locked -p inf-native --lib --crate-type cdylib --profile "$profile" --target "$target"
    mkdir -p "$libs/$abi"
    cp "target/$target/${profile/dev/debug}/libinfinity.so" "$libs/$abi/"
    # Phones with pages of 16 KB load nothing that is aligned to less.
    "$bin/llvm-readelf" -lW "$libs/$abi/libinfinity.so" | awk '$1 == "LOAD" && $NF != "0x4000" && $NF != "0x10000" { bad = 1 } END { exit bad }' || [ "$abi" = armeabi-v7a ] || { echo "not aligned to 16 KB" >&2; exit 1; }
    ls -l "$libs/$abi"
  done
}

what=${1:-debug}; shift || true
if [ "$what" = engine ]; then
  if [ $# -gt 0 ]; then engine "$@"; else engine arm64-v8a armeabi-v7a x86_64; fi
  exit
fi
ls "$libs"/*/libinfinity.so >/dev/null 2>&1 || engine arm64-v8a armeabi-v7a x86_64
cd platforms/android
gradle=${GRADLE:-./gradlew}
case $what in
  debug) "$gradle" --no-daemon assembleDebug ;;
  # Packages for one processor each and a bundle for all of them cannot be made in one go.
  release) "$gradle" --no-daemon lintRelease assembleRelease; "$gradle" --no-daemon bundleRelease ;;
  *) echo "debug or release?" >&2; exit 1 ;;
esac
find app/build/outputs \( -name '*.apk' -o -name '*.aab' \) -exec ls -l {} +
