#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

cargo packager --release --formats app
app=target/release/CCopy.app
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
arch=$(uname -m)
case "$arch" in
  arm64) arch=aarch64 ;;
  x86_64) arch=x64 ;;
esac
dmg="target/release/CCopy_${version}_${arch}.dmg"

codesign --force --sign - --timestamp=none "$app"
work=$(mktemp -d)
mounted=false
cleanup() {
  if $mounted; then
    hdiutil detach "$work/mount" || return 1
  fi
  rm -rf "$work"
}
trap cleanup EXIT
mkdir "$work/image" "$work/mount"
ditto "$app" "$work/image/CCopy.app"
ln -s /Applications "$work/image/Applications"
hdiutil create -ov -volname CCopy -srcfolder "$work/image" -format UDZO "$dmg"
codesign --force --sign - --timestamp=none "$dmg"
codesign --verify --verbose=2 "$dmg"

hdiutil attach -readonly -nobrowse -mountpoint "$work/mount" "$dmg"
mounted=true
installed="$work/mount/CCopy.app"
codesign --verify --deep --strict --verbose=2 "$installed"
test "$(plutil -extract LSUIElement raw "$installed/Contents/Info.plist")" = true
