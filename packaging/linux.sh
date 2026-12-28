#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

profile=${PROFILE:-release}
data="${XDG_DATA_HOME:-$HOME/.local/share}"
program="$HOME/.local/bin/eagle"
extension=eagle@lordjoaosouza.github.io
packaged=bin/eagle
built="target/$profile/eagle"
staging=dist/staging

build() {
  if ! command -v clang >/dev/null; then
    local gcc_headers
    gcc_headers=$(find /usr/lib/gcc -mindepth 3 -maxdepth 3 -name include 2>/dev/null | sort -V | tail -1)
    export BINDGEN_EXTRA_CLANG_ARGS="-I$gcc_headers ${BINDGEN_EXTRA_CLANG_ARGS:-}"
  fi
  cargo build --locked --profile "$profile"
}

install_program() {
  install -Dm755 "$built" "$program"
}

install_icon() {
  install -Dm644 assets/app-256.png "$data/icons/hicolor/256x256/apps/eagle.png"
}

add_icon_to_themes() {
  local theme
  for theme in "$data"/icons/Tela-circle* "$HOME"/.icons/Tela-circle*; do
    if [[ -w "$theme/scalable/apps" && ! -L "$theme/scalable" ]]; then
      install -m644 assets/tela-circle.svg "$theme/scalable/apps/eagle.svg"
    fi
    if [[ -f "$theme/index.theme" ]]; then
      gtk-update-icon-cache -qf "$theme" 2>/dev/null || true
    fi
  done
}

install_launcher() {
  local command=$1
  mkdir -p "$data/applications"
  cat >"$data/applications/eagle.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=Eagle
Comment=Control your computers over your tailnet
Comment[pt_BR]=Controle seus computadores pela sua tailnet
Exec=$command
Icon=eagle
Categories=Network;RemoteAccess;
StartupWMClass=eagle
ENTRY
}

install_extension() {
  local target="$data/gnome-shell/extensions/$extension"
  mkdir -p "$target/os"
  install -m644 packaging/gnome/{metadata.json,extension.js,stylesheet.css} "$target/"
  install -m644 assets/eagle.svg "$target/eagle-symbolic.svg"
  install -m644 assets/eagle-on.svg "$target/eagle-on-symbolic.svg"
  install -m644 assets/os/*.png "$target/os/"
}

enable_extension_at_next_login() {
  local enabled
  enabled=$(gsettings get org.gnome.shell enabled-extensions 2>/dev/null || echo "@as []")
  if [[ "$enabled" == *"'$extension'"* ]]; then
    return
  elif [[ "$enabled" == "@as []" || "$enabled" == "[]" ]]; then
    enabled="['$extension']"
  else
    enabled="${enabled%]}, '$extension']"
  fi
  gsettings set org.gnome.shell enabled-extensions "$enabled" 2>/dev/null || true
}

libraries_it_links() {
  local program=$1 debian
  debian=$(mktemp -d)
  mkdir "$debian/debian"
  touch "$debian/debian/control"
  (cd "$debian" && dpkg-shlibdeps -O "$program") | sed 's/^shlibs:Depends=//'
  rm -rf "$debian"
}

describe_deb() {
  local libraries
  libraries=$(libraries_it_links "$PWD/$program")
  cat <<CONTROL
Package: eagle
Version: $(scripts/version.py)
Architecture: $(dpkg --print-architecture)
Maintainer: lordjoaosouza <lordjoaosouza@users.noreply.github.com>
Homepage: https://github.com/lordjoaosouza/eagle
Section: net
Priority: optional
Installed-Size: $(du -sk "$staging/usr" | cut -f1)
Depends: $libraries, iproute2, libvulkan1, libwayland-client0, libxkbcommon0
Recommends: fontconfig, gvfs-backends, libglib2.0-bin, libva-drm2, libva2, mesa-vulkan-drivers
Suggests: tailscale
Description: remote desktop over your tailnet
 Shows and controls the screen of your other computers, opens their files and
 plays their sound. Tailscale carries everything, so there is no account and no
 server in the middle.
CONTROL
}

package_deb() {
  local name docs="$staging/usr/share/doc/eagle"
  name="dist/eagle_$(scripts/version.py)_$(dpkg --print-architecture).deb"
  program="$staging/usr/bin/eagle"
  data="$staging/usr/share"
  umask 022
  rm -rf "$staging"
  install_program
  install_icon
  install_launcher eagle
  install_extension
  install -Dm644 LICENSE "$docs/copyright"
  scripts/notices.sh "$docs/THIRD-PARTY.txt"
  mkdir "$staging/DEBIAN"
  describe_deb >"$staging/DEBIAN/control"
  dpkg-deb --root-owner-group --build "$staging" "$name"
  rm -rf "$staging"
  echo "Built $name"
}

package_tar() {
  local name folder
  name="eagle-$(scripts/version.py)-linux-$(uname -m)"
  folder="dist/$name"
  rm -rf "$folder"
  install -Dm755 "$built" "$folder/$packaged"
  install -Dm755 packaging/linux.sh "$folder/packaging/linux.sh"
  mkdir -p "$folder/assets/os"
  install -m644 assets/{app-256.png,eagle.svg,eagle-on.svg,tela-circle.svg} "$folder/assets/"
  install -m644 assets/os/*.png "$folder/assets/os/"
  cp -R packaging/gnome "$folder/packaging/gnome"
  cp LICENSE "$folder/"
  scripts/notices.sh "$folder/THIRD-PARTY.txt"
  tar -C dist --owner=0 --group=0 --sort=name -czf "dist/$name.tar.gz" "$name"
  rm -rf "$folder"
  echo "Built dist/$name.tar.gz"
}

install_everything() {
  install_program
  install_icon
  add_icon_to_themes
  install_launcher "\"$program\""
  if command -v gnome-shell >/dev/null; then
    install_extension
    if ! gnome-extensions enable "$extension" 2>/dev/null; then
      enable_extension_at_next_login
      echo "The top bar menu shows up after logging out and back in."
    fi
  fi
  echo "Installed at $program"
}

if [[ -x "$packaged" ]]; then
  built=$packaged
else
  build
fi
case "${1:-}" in
  --package)
    package_tar
    package_deb
    ;;
  *) install_everything ;;
esac
