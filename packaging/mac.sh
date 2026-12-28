#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

profile=${PROFILE:-release}
app=dist/Eagle.app
installed="$HOME/Applications/Eagle.app"
identity=${SIGN_IDENTITY:--}

sign() {
  local timestamp=--timestamp=none
  if [[ "$identity" == "Developer ID"* ]]; then
    timestamp=--timestamp
  fi
  codesign --force --options runtime "$timestamp" --sign "$identity" "$1"
}

bundle() {
  local notices=${1:-}
  cargo build --locked --profile "$profile"
  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp "target/$profile/eagle" "$app/Contents/MacOS/eagle"
  cp packaging/Info.plist "$app/Contents/Info.plist"
  cp -R packaging/en.lproj packaging/pt-BR.lproj "$app/Contents/Resources/"
  cp packaging/Eagle.icns packaging/Assets.car packaging/os/*.icns LICENSE "$app/Contents/Resources/"
  if [[ -n "$notices" ]]; then
    scripts/notices.sh "$app/Contents/Resources/THIRD-PARTY.txt"
  fi
  sign "$app"
  echo "Built $app ($(du -sh "$app" | cut -f1 | tr -d ' '))"
}

restart_background_process() {
  if pkill -f "^$installed/Contents/MacOS/eagle\$" 2>/dev/null; then
    sleep 1
  fi
  open -n "$installed"
}

install_for_this_user() {
  mkdir -p "$HOME/Applications"
  rm -rf "$installed"
  mv "$app" "$installed"
  rmdir dist 2>/dev/null || true
  restart_background_process
  echo "Installed at $installed"
}

package_name() {
  echo "dist/Eagle-$(scripts/version.py)-macos-$(uname -m).dmg"
}

package() {
  local name disk=dist/disk
  name=$(package_name)
  rm -rf "$disk"
  mkdir "$disk"
  mv "$app" "$disk/"
  ln -s /Applications "$disk/Applications"
  hdiutil create -quiet -ov -volname Eagle -srcfolder "$disk" -fs HFS+ -format ULFO "$name"
  if [[ "$identity" != - ]]; then
    sign "$name"
  fi
  rm -rf "$disk"
  echo "Built $name"
}

take_app_out() {
  local package=$1 to=$2 disk
  disk=$(mktemp -d)
  hdiutil verify -quiet "$package"
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$disk" "$package"
  rm -rf "$to"
  ditto "$disk/Eagle.app" "$to"
  hdiutil detach -quiet "$disk"
  rmdir "$disk"
}

try_package() {
  local folder
  folder=$(mktemp -d)
  take_app_out "$1" "$folder/Eagle.app"
  codesign --verify --strict --verbose "$folder/Eagle.app"
  "$folder/Eagle.app/Contents/MacOS/eagle" --version | grep --fixed-strings --line-regexp "$(scripts/version.py)"
  rm -rf "$folder"
}

sign_package() {
  mkdir -p dist
  take_app_out "$1" "$app"
  sign "$app"
  package
}

have_apple_check_it() {
  local package=$1
  xcrun notarytool submit "$package" --wait --timeout 45m \
    --key "$NOTARY_KEY_FILE" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER"
  xcrun stapler staple "$package"
  spctl --assess --type open --context context:primary-signature --verbose "$package"
}

case "${1:-}" in
  --package)
    bundle with-notices
    package
    ;;
  --sign)
    sign_package "$2"
    ;;
  --notarize)
    have_apple_check_it "$(package_name)"
    ;;
  --try)
    try_package "$2"
    ;;
  --install | --instalar)
    bundle
    install_for_this_user
    ;;
  *) bundle ;;
esac
