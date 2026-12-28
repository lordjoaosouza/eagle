#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

profile=${PROFILE:-release}
app=dist/Eagle.app
installed="$HOME/Applications/Eagle.app"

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
  codesign --force --sign "${SIGN_IDENTITY:--}" "$app"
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

package() {
  local name disk=dist/disk
  name="dist/Eagle-$(scripts/version.py)-macos-$(uname -m).dmg"
  rm -rf "$disk"
  mkdir "$disk"
  mv "$app" "$disk/"
  ln -s /Applications "$disk/Applications"
  hdiutil create -quiet -ov -volname Eagle -srcfolder "$disk" -fs HFS+ -format ULFO "$name"
  if [[ -n "${SIGN_IDENTITY:-}" ]]; then
    codesign --sign "$SIGN_IDENTITY" "$name"
  fi
  rm -rf "$disk"
  echo "Built $name"
}

case "${1:-}" in
  --package)
    bundle with-notices
    package
    ;;
  --install | --instalar)
    bundle
    install_for_this_user
    ;;
  *) bundle ;;
esac
