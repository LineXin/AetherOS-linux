#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/output"
BUILD_DIR="$ROOT/build-lb"
VERSION="2.2.0"

DE="${1:-${AETHEROS_DE:-xfce}}"
DE="$(printf '%s' "$DE" | tr '[:upper:]' '[:lower:]')"
case "$DE" in
  xfce|gnome|i3|icewm|mate|cinnamon|lxqt|openbox|fluxbox|installer) ;;
  *)
    echo "ERROR: Unsupported edition '$DE'. Choose 'xfce', 'gnome', 'i3', 'icewm', 'mate', 'cinnamon', 'lxqt', 'openbox', 'fluxbox' or 'installer'." >&2
    exit 2
    ;;
esac

ARCH="${AETHEROS_ARCH:-${2:-amd64}}"
ARCH="$(printf '%s' "$ARCH" | tr '[:upper:]' '[:lower:]')"
case "$ARCH" in
  amd64|arm64) ;;
  aarch64) ARCH="arm64" ;;
  x86_64) ARCH="amd64" ;;
  *)
    echo "ERROR: Unsupported architecture '$ARCH'. Choose 'amd64' or 'arm64'." >&2
    exit 2
    ;;
esac

HOST_ARCH="$(uname -m)"
case "$HOST_ARCH" in
  x86_64) HOST_ARCH="amd64" ;;
  aarch64) HOST_ARCH="arm64" ;;
esac

if [ "$ARCH" = "amd64" ]; then
  COMMON_LIST="$ROOT/config/packages/common.txt"
else
  COMMON_LIST="$ROOT/config/packages/common.${ARCH}.txt"
  if [ ! -f "$COMMON_LIST" ]; then
    echo "ERROR: $COMMON_LIST is missing; cannot build the ${ARCH} edition." >&2
    exit 2
  fi
fi

DE_UPPER="$(printf '%s' "$DE" | tr '[:lower:]' '[:upper:]')"
OUTPUT_NAME="AetherOS-${VERSION}-${ARCH}-${DE_UPPER}.iso"
OUTPUT_ISO="$OUT/$OUTPUT_NAME"

SUDO=""
if [ "$(id -u)" -ne 0 ]; then
  SUDO="sudo"
fi

BUILD_RUST_APPS=false
if [ "$ARCH" = "$HOST_ARCH" ]; then
  BUILD_RUST_APPS=true
else
  echo "WARNING: building $ARCH on $HOST_ARCH; native Rust applications are not compiled." >&2
  echo "         Build inside an $ARCH container/runner (as the CI workflows do)." >&2
fi

if [ "$BUILD_RUST_APPS" = true ] && command -v cargo >/dev/null 2>&1 && [ -f "$ROOT/aetherhub/Cargo.toml" ]; then
  echo "Building AetherHub (Rust + GTK4)..."
  cargo build --release --manifest-path "$ROOT/aetherhub/Cargo.toml"
  install -D -m 0755 "$ROOT/aetherhub/target/release/aetherhub" \
    "$ROOT/config/includes.chroot/usr/local/bin/aetherhub"
fi

if [ "$BUILD_RUST_APPS" = true ] && command -v cargo >/dev/null 2>&1 && [ -f "$ROOT/aetheros-welcome/Cargo.toml" ]; then
  echo "Building AetherOS Welcome (Rust + GTK4)..."
  cargo build --release --manifest-path "$ROOT/aetheros-welcome/Cargo.toml"
  install -D -m 0755 "$ROOT/aetheros-welcome/target/release/aetheros-welcome" \
    "$ROOT/config/includes.chroot/usr/local/bin/aetheros-welcome"
fi

if [ "$BUILD_RUST_APPS" = true ] && command -v cargo >/dev/null 2>&1 && [ -f "$ROOT/aether-installer/Cargo.toml" ]; then
  echo "Building Aether Installer (Rust + GTK4)..."
  cargo build --release --manifest-path "$ROOT/aether-installer/Cargo.toml"
  install -D -m 0755 "$ROOT/aether-installer/target/release/aether-installer" \
    "$ROOT/config/includes.chroot/usr/local/bin/aether-installer"
  install -D -m 0755 "$ROOT/aether-installer/target/release/aether-install-engine" \
    "$ROOT/config/includes.chroot/usr/local/bin/aether-install-engine"
  install -D -m 0644 "$ROOT/aether-installer/org.aetheros.installer.desktop" \
    "$ROOT/config/includes.chroot/usr/share/applications/org.aetheros.installer.desktop"
fi

if [ "$BUILD_RUST_APPS" = true ] && command -v cargo >/dev/null 2>&1 && [ -f "$ROOT/aetherstore/Cargo.toml" ]; then
  echo "Building AetherStore (Rust + GTK4)..."
  cargo build --release --manifest-path "$ROOT/aetherstore/Cargo.toml"
  install -D -m 0755 "$ROOT/aetherstore/target/release/aetherstore" \
    "$ROOT/config/includes.chroot/usr/local/bin/aetherstore"
fi

if [ "$BUILD_RUST_APPS" = true ] && command -v cargo >/dev/null 2>&1 && [ -f "$ROOT/aetheros-firstboot/Cargo.toml" ]; then
  echo "Building AetherOS First Boot Setup (Rust + GTK4)..."
  cargo build --release --manifest-path "$ROOT/aetheros-firstboot/Cargo.toml"
  install -D -m 0755 "$ROOT/aetheros-firstboot/target/release/aetheros-firstboot" \
    "$ROOT/config/includes.chroot/usr/local/bin/aetheros-firstboot"
fi

mkdir -p "$OUT" "$BUILD_DIR"
rm -f "$OUT"/*.iso "$OUT"/*.part-* "$OUT/SHA256SUMS"

bash "$ROOT/scripts/prepare-live-build.sh"

cd "$BUILD_DIR"
$SUDO lb clean --purge || true
rm -rf config auto local
cp -a "$ROOT/config" "$BUILD_DIR/config"
if [ "$DE" = "installer" ]; then
  # The installer edition opens only the graphical installer at login.
  rm -f "$BUILD_DIR/config/includes.chroot/etc/xdg/autostart/aetheros-welcome.desktop"
fi
mkdir -p "$BUILD_DIR/config/includes.chroot/etc/aetheros"
# The installer feeds these manifests to apt-get through xargs, so they must hold
# package names only: drop comments and blank lines.
grep -vE '^(live-|gparted|testdisk|debootstrap|arch-install-scripts|squashfs-tools)' \
  "$COMMON_LIST" | grep -vE '^[[:space:]]*(#|$)' \
  > "$BUILD_DIR/config/includes.chroot/etc/aetheros/packages-base.txt"
cp -f "$COMMON_LIST" "$BUILD_DIR/config/package-lists/common.list.chroot"
cp -f "$ROOT/config/packages/${DE}.txt" "$BUILD_DIR/config/package-lists/desktop.list.chroot"
grep -vE '^[[:space:]]*(#|$)' "$ROOT/config/packages/${DE}.txt" \
  > "$BUILD_DIR/config/includes.chroot/etc/aetheros/desktop-packages.txt"
# Ship every desktop manifest so the installer can install the desktop the user
# picks even when it differs from this ISO edition (online installs).
mkdir -p "$BUILD_DIR/config/includes.chroot/etc/aetheros/desktops"
for manifest in "$ROOT"/config/packages/*.txt; do
  name="$(basename "$manifest" .txt)"
  case "$name" in
    common|common.*|aetherhub|installer) continue ;;
  esac
  grep -vE '^[[:space:]]*(#|$)' "$manifest" \
    > "$BUILD_DIR/config/includes.chroot/etc/aetheros/desktops/${name}.txt"
done

export MKSQUASHFS_OPTIONS="-b 1M -processors $(nproc)"

LB_ARCH_ARGS=(--architectures "$ARCH")
if [ "$ARCH" = "arm64" ]; then
  # ARM64 uses UEFI only: there is no BIOS/isolinux/syslinux path.
  LB_ARCH_ARGS+=(--bootloaders grub-efi --linux-flavours arm64)
fi

BOOTAPPEND="boot=live components username=aetheros user-fullname=AetherOS hostname=aetheros quiet splash"
if [ "$DE" = "installer" ]; then
  # The autostart entry starts the graphical installer only with this parameter.
  BOOTAPPEND="$BOOTAPPEND aetheros.installer=1"
fi

lb config \
  --mode debian \
  --distribution trixie \
  "${LB_ARCH_ARGS[@]}" \
  --archive-areas "main contrib non-free-firmware" \
  --mirror-bootstrap "http://deb.debian.org/debian" \
  --mirror-chroot "http://deb.debian.org/debian" \
  --mirror-binary "http://deb.debian.org/debian" \
  --binary-images iso-hybrid \
  --bootappend-live "${BOOTAPPEND}" \
  --iso-application "AetherOS" \
  --iso-publisher "AetherOS" \
  --iso-volume "AetherOS-${DE_UPPER}" \
  --compression gzip \
  --apt-recommends false \
  --memtest none \
  --win32-loader false \
  --firmware-binary false

LOG_FILE="$OUT/lb-build.log"
echo "Running live-build (compact log; full log at $LOG_FILE)..."
set +e
$SUDO lb build 2>&1 | tee "$LOG_FILE" | stdbuf -oL grep -E '^(P:|W:|E:|ERROR)'
LB_RC=${PIPESTATUS[0]}
set -e
if [ "$LB_RC" -ne 0 ]; then
  echo "ERROR: lb build failed (exit $LB_RC). Last 80 lines:" >&2
  tail -n 80 "$LOG_FILE" >&2
  exit "$LB_RC"
fi

BUILT_ISO="$(find "$BUILD_DIR" -maxdepth 1 -name '*.iso' -print -quit)"
if [ -z "$BUILT_ISO" ] || [ ! -s "$BUILT_ISO" ]; then
  echo "ERROR: live-build did not produce an ISO." >&2
  exit 1
fi

mv "$BUILT_ISO" "$OUTPUT_ISO"
(cd "$OUT" && sha256sum "$OUTPUT_NAME" >> SHA256SUMS)

ISO_SIZE=$(stat -c '%s' "$OUTPUT_ISO")
if [ "$ISO_SIZE" -ge 1992294400 ]; then
  echo "Splitting $OUTPUT_NAME into GitHub Release-compatible chunks..."
  split --bytes=1900M --numeric-suffixes=1 --suffix-length=2 "$OUTPUT_ISO" "$OUT/$OUTPUT_NAME.part-"
  rm -f "$OUTPUT_ISO"
else
  echo "$OUTPUT_NAME is under 1900 MiB (${ISO_SIZE} bytes); keeping single .iso file."
fi

echo "AetherOS ${DE_UPPER} ${ARCH} Live ISO is ready."
