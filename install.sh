#!/bin/sh
set -eu

REPO="Nirusaki-Malaal/phantom-tkl-driver"
PKG_NAME="phantom-tkl"
API_URL="https://api.github.com/repos/${REPO}/releases/latest"

log() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
err() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || err "missing required command: $1"
}

need_cmd curl
need_cmd uname

TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT

find_asset_url() {
  suffix="$1"
  curl -fsSL "$API_URL" \
    | grep -oE '"browser_download_url": *"[^"]+"' \
    | cut -d'"' -f4 \
    | grep -F "$suffix" \
    | head -n1
}

download() {
  url="$1"
  out="$2"
  [ -n "$url" ] || err "no matching release asset found at ${API_URL}"
  log "Downloading $(basename "$url")..."
  curl -fL --progress-bar "$url" -o "$out"
}

OS=$(uname -s)
ARCH=$(uname -m)

case "$OS" in
  Darwin)
    [ "$ARCH" = "arm64" ] || err "prebuilt macOS binary is arm64 (Apple Silicon); build from source on ${ARCH}"
    URL=$(find_asset_url "macos-arm64.tar.gz")
    ARCHIVE="${TMPDIR}/phantom-tkl-macos.tar.gz"
    download "$URL" "$ARCHIVE"
    tar -xzf "$ARCHIVE" -C "$TMPDIR"

    if command -v brew >/dev/null 2>&1; then
      if ! brew list gtk4 >/dev/null 2>&1 || ! brew list librsvg >/dev/null 2>&1; then
        log "Installing runtime libraries (gtk4, librsvg) via Homebrew..."
        brew install gtk4 librsvg
      fi
    fi

    DEST="/usr/local/bin/phantom-tkl-gui"
    if [ -w /usr/local/bin ] || mkdir -p /usr/local/bin 2>/dev/null; then
      install -m 0755 "${TMPDIR}/phantom-tkl-gui" "$DEST"
    else
      log "Installing to ${DEST} (requires sudo)..."
      sudo install -m 0755 "${TMPDIR}/phantom-tkl-gui" "$DEST"
    fi
    log "Installed ${DEST}. Run: phantom-tkl-gui"
    ;;

  Linux)
    [ "$ARCH" = "x86_64" ] || err "prebuilt Linux packages are x86_64; build from source on ${ARCH}"

    DISTRO=""
    LIKE=""
    if [ -r /etc/os-release ]; then
      # shellcheck disable=SC1091
      . /etc/os-release
      DISTRO="${ID:-}"
      LIKE="${ID_LIKE:-}"
    fi

    match_distro() {
      case " ${DISTRO} ${LIKE} " in
        *" $1 "*) return 0 ;;
        *) return 1 ;;
      esac
    }

    if command -v pacman >/dev/null 2>&1 && (match_distro arch || match_distro cachyos || match_distro endeavouros || match_distro manjaro); then
      URL=$(find_asset_url ".pkg.tar.zst")
      PKG="${TMPDIR}/phantom-tkl.pkg.tar.zst"
      download "$URL" "$PKG"
      log "Installing/updating ${PKG_NAME} via pacman..."
      sudo pacman -U --noconfirm "$PKG"
      log "Done. Uninstall anytime with: sudo pacman -R ${PKG_NAME}"

    elif command -v apt-get >/dev/null 2>&1 && (match_distro debian || match_distro ubuntu || match_distro pop || match_distro linuxmint); then
      URL=$(find_asset_url ".deb")
      PKG="${TMPDIR}/phantom-tkl.deb"
      download "$URL" "$PKG"
      log "Installing/updating ${PKG_NAME} via apt..."
      sudo apt-get update -qq
      sudo apt-get install -y --reinstall "$PKG"
      log "Done. Uninstall anytime with: sudo apt remove ${PKG_NAME}"

    elif command -v dnf >/dev/null 2>&1 && (match_distro fedora || match_distro rhel || match_distro centos || match_distro nobara); then
      URL=$(find_asset_url ".rpm")
      PKG="${TMPDIR}/phantom-tkl.rpm"
      download "$URL" "$PKG"
      log "Installing/updating ${PKG_NAME} via dnf..."
      if rpm -q "$PKG_NAME" >/dev/null 2>&1; then
        sudo dnf upgrade -y "$PKG" || sudo dnf reinstall -y "$PKG"
      else
        sudo dnf install -y "$PKG"
      fi
      log "Done. Uninstall anytime with: sudo dnf remove ${PKG_NAME}"

    else
      URL=$(find_asset_url ".AppImage")
      mkdir -p "${HOME}/.local/bin" "${HOME}/.local/share/applications" "${HOME}/.local/share/icons/hicolor/scalable/apps"
      APP="${HOME}/.local/bin/phantom-tkl-gui"
      download "$URL" "$APP"
      chmod +x "$APP"

      cat > "${HOME}/.local/share/applications/io.github.phantom.Studio.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Phantom Studio
Comment=Lighting, keys and macros for the Phantom TKL keyboard
Exec=${APP}
Icon=io.github.phantom.Studio
Terminal=false
Categories=Settings;HardwareSettings;
StartupNotify=true
StartupWMClass=io.github.phantom.Studio
EOF

      if command -v udevadm >/dev/null 2>&1; then
        log "Installing udev rule (requires sudo)..."
        printf 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="320f", ATTRS{idProduct}=="505b", MODE="0660", TAG+="uaccess"\nKERNEL=="uinput", MODE="0660", GROUP="input", TAG+="uaccess"\n' \
          | sudo tee /etc/udev/rules.d/99-phantom-tkl.rules >/dev/null
        sudo udevadm control --reload-rules
        sudo udevadm trigger
      fi
      log "Installed AppImage to ${APP}. Run: phantom-tkl-gui"
    fi

    log "Replug the keyboard if it is currently connected so udev rules apply."
    ;;

  *)
    err "unsupported OS: ${OS}"
    ;;
esac
