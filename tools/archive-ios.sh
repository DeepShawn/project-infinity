#!/usr/bin/env bash
# Run after xcodegen on a macOS runner. Never upload a provisioning profile,
# keychain or export directory. Only the IPA or the unsigned archive may leave.
set -euo pipefail
umask 077
cd "$(dirname "$0")/../platforms/ios"
out="$PWD/build/delivery"
mkdir -p "$out"
archive() {
  local path=$1
  shift
  xcodebuild archive -project Infinity.xcodeproj -scheme Infinity -configuration Release \
    -destination 'generic/platform=iOS' -archivePath "$path" \
    INFINITY_NUMBER="${INFINITY_NUMBER:-1}" "$@" | grep -vE "^(    |export|cd |$)" | tail -30
}
record() {
  if [[ -n "${GITHUB_OUTPUT:-}" ]]; then echo "signed=$1" >> "$GITHUB_OUTPUT"; fi
}
if [[ -z "${INFINITY_IOS_P12:-}" && -z "${INFINITY_IOS_PROFILE:-}" && -z "${INFINITY_IOS_PASSWORD:-}" ]]; then
  archive "$PWD/build/Infinity.xcarchive" CODE_SIGNING_ALLOWED=NO
  ditto -c -k --keepParent build/Infinity.xcarchive "$out/infinity-ios-待签名.xcarchive.zip"
  echo "::notice::缺少 iOS 分发凭据。归档待签名，未导出 IPA。"
  record false
  exit 0
fi
if [[ -z "${INFINITY_IOS_P12:-}" || -z "${INFINITY_IOS_PROFILE:-}" || -z "${INFINITY_IOS_PASSWORD:-}" ]]; then
  echo "::error::签名材料不完整。需同时提供 INFINITY_IOS_P12、INFINITY_IOS_PASSWORD 和 INFINITY_IOS_PROFILE。"
  exit 1
fi
[[ $(uname -s) == Darwin ]] || { echo "需要 macOS 和 Xcode" >&2; exit 1; }

work=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/infinity-ios.XXXXXX")
chain="$work/temporary.keychain-db"
installed=""
previous=()
cleanup() {
  set +e
  if [[ -n "$installed" ]]; then rm -f "$installed"; fi
  if [[ ${#previous[@]} -gt 0 ]]; then security list-keychains -d user -s "${previous[@]}"; fi
  security delete-keychain "$chain" 2>/dev/null
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP
printf %s "$INFINITY_IOS_P12" | base64 -D > "$work/sign.p12"
printf %s "$INFINITY_IOS_PROFILE" | base64 -D > "$work/app.mobileprovision"
unset INFINITY_IOS_P12 INFINITY_IOS_PROFILE
security cms -D -i "$work/app.mobileprovision" > "$work/profile.plist"
while IFS= read -r path; do
  [[ -n "$path" ]] && previous+=("$path")
done < <(security list-keychains -d user | sed -E 's/^[[:space:]]*"//;s/"$//')
[[ ${#previous[@]} -gt 0 ]] || { echo "无法读取原钥匙串列表"; exit 1; }
password=$(openssl rand -hex 32)
security create-keychain -p "$password" "$chain"
security set-keychain-settings -lut 5400 "$chain"
security unlock-keychain -p "$password" "$chain"
security import "$work/sign.p12" -k "$chain" -P "$INFINITY_IOS_PASSWORD" -T /usr/bin/codesign -T /usr/bin/security >/dev/null
unset INFINITY_IOS_PASSWORD
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$chain" >/dev/null
unset password
security list-keychains -d user -s "$chain" "${previous[@]}"
security find-identity -v -p codesigning "$chain" > "$work/identities"
python3 ../../tools/apple_profile.py "$work"
read -r team profile certificate method < "$work/signing"
dir="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
mkdir -p "$dir"
if [[ -e "$dir/$profile.mobileprovision" ]]; then
  cmp -s "$dir/$profile.mobileprovision" "$work/app.mobileprovision" || { echo "已安装同名但不同内容的描述文件"; exit 1; }
else
  installed="$dir/$profile.mobileprovision"
  cp "$work/app.mobileprovision" "$installed"
fi
archive "$work/Infinity.xcarchive" CODE_SIGN_STYLE=Manual DEVELOPMENT_TEAM="$team" \
  CODE_SIGN_IDENTITY="$certificate" PROVISIONING_PROFILE_SPECIFIER="$profile"
xcodebuild -exportArchive -archivePath "$work/Infinity.xcarchive" -exportPath "$work/export" \
  -exportOptionsPlist "$work/ExportOptions.plist" | tail -15
files=("$work/export/"*.ipa)
[[ ${#files[@]} -eq 1 && -s "${files[0]}" ]] || { echo "未导出唯一的 IPA"; exit 1; }
ditto -x -k "${files[0]}" "$work/verify"
app="$work/verify/Payload/Infinity.app"
codesign --verify --strict --deep "$app"
[[ -s "$app/embedded.mobileprovision" ]] || { echo "缺少描述文件"; exit 1; }
cp "${files[0]}" "$out/infinity-ios-$method.ipa"
echo "::notice::已在本地完成 iOS 签名和导出，分发类型为 $method。未上传商店。"
record true
