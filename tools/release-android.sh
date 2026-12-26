#!/usr/bin/env bash
# Assemble the release set, and label all unsealed bundles as well as APKs.
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."
signed=false
if [[ -n "${INFINITY_KEYSTORE_BASE64:-}${INFINITY_KEYSTORE_PASSWORD:-}${INFINITY_KEY_ALIAS:-}${INFINITY_KEY_PASSWORD:-}" ]]; then
  : "${INFINITY_KEYSTORE_BASE64:?缺少 Android 密钥库}"
  : "${INFINITY_KEYSTORE_PASSWORD:?缺少 Android 密钥库密码}"
  : "${INFINITY_KEY_ALIAS:?缺少 Android 密钥别名}"
  : "${INFINITY_KEY_PASSWORD:?缺少 Android 签名密码}"
  dir=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/infinity-android.XXXXXX")
  trap 'rm -rf "$dir"' EXIT
  trap 'exit 1' HUP TERM INT
  export INFINITY_KEYSTORE="$dir/release.keystore"
  printf %s "$INFINITY_KEYSTORE_BASE64" | base64 --decode > "$INFINITY_KEYSTORE"
  unset INFINITY_KEYSTORE_BASE64
  signed=true
else
  unset INFINITY_KEYSTORE
  echo "::notice::Release APK 和 AAB 待签名。可直接安装 Debug APK。"
fi
tools/build-android.sh release
unset INFINITY_KEYSTORE INFINITY_KEYSTORE_PASSWORD INFINITY_KEY_ALIAS INFINITY_KEY_PASSWORD
build="$ANDROID_HOME/build-tools/36.0.0"
out=platforms/android/app/build/outputs
apks=("$out"/apk/release/*.apk)
bundles=("$out"/bundle/release/*.aab)
for file in "${apks[@]}" "${bundles[@]}"; do
  [[ -s "$file" ]] || { echo "缺少发行文件 $file" >&2; exit 1; }
  if [[ $file == *.apk ]]; then
    "$build/zipalign" -c -P 16 4 "$file"
    if [[ $signed == true ]]; then "$build/apksigner" verify "$file"; fi
  elif [[ $signed == true ]]; then
    jarsigner -J-Duser.language=en -verify "$file" | grep -F 'jar verified.'
  fi
  if [[ $signed == false && $file != *-unsigned.* ]]; then
    mv "$file" "${file%.*}-unsigned.${file##*.}"
  fi
done
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then echo "signed=$signed" >> "$GITHUB_OUTPUT"; fi
