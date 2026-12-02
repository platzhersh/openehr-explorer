#!/usr/bin/env bash
# Strip bundled libwayland-* from the Tauri AppImage and repack it (OEH-92).
#
# The bundled libwayland clashes with the newer system Mesa/EGL stack on recent
# distros (e.g. Ubuntu 26.04) and aborts with EGL_BAD_PARAMETER. libwayland is
# present on every Linux desktop, so the system copy is used instead.
#
# Usage: strip-appimage-wayland.sh [appimage-dir]
# The repacked AppImage embeds zsync update information (OEH-99) so AppImageUpdate
# and similar tools can update it, and a matching .AppImage.zsync is written next to
# it (needs `zsyncmake`, apt package `zsync`).
# If TAURI_SIGNING_PRIVATE_KEY is set, the repacked AppImage is re-signed so the
# updater signature (.AppImage.sig) stays valid. Signing must stay after the repack:
# the embedded update information changes the file.
set -euo pipefail

DIR="${1:-src-tauri/target/release/bundle/appimage}"
cd "$DIR"

shopt -s nullglob
candidates=(./*.AppImage)
if [[ ${#candidates[@]} -eq 0 ]]; then
  echo "No AppImage found in $DIR" >&2
  exit 1
fi
APPIMAGE=$(basename "${candidates[0]}")
ARCH_NAME=$(uname -m)

# Pinned appimagetool release, verified by checksum (no unpinned "continuous" build).
APPIMAGETOOL_VERSION=1.9.0
case "$ARCH_NAME" in
  x86_64) APPIMAGETOOL_SHA256=46fdd785094c7f6e545b61afcfb0f3d98d8eab243f644b4b17698c01d06083d1 ;;
  aarch64) APPIMAGETOOL_SHA256=04f45ea45b5aa07bb2b071aed9dbf7a5185d3953b11b47358c1311f11ea94a96 ;;
  *) echo "Unsupported architecture: $ARCH_NAME" >&2; exit 1 ;;
esac

rm -rf squashfs-root
"./$APPIMAGE" --appimage-extract >/dev/null

# --appimage-extract creates directories as 0700; appimagetool packs modes as-is, and
# the AppImage must stay readable/traversable by other users (catalog sandbox).
chmod -R u=rwX,go=rX squashfs-root

echo "Removing bundled Wayland libraries:"
# Matches include non-empty doc directories (usr/share/doc/libwayland-*), which
# `find -delete` refuses to remove; use rm -rf and -prune so we don't descend into them.
find squashfs-root -name 'libwayland-*' -print -prune -exec rm -rf {} +

curl --proto "=https" --tlsv1.2 -fsSL -o appimagetool \
  "https://github.com/AppImage/appimagetool/releases/download/${APPIMAGETOOL_VERSION}/appimagetool-${ARCH_NAME}.AppImage"
echo "${APPIMAGETOOL_SHA256}  appimagetool" | sha256sum -c -
chmod +x appimagetool

# Release assets are named e.g. openEHR.Explorer_0.9.5_amd64.AppImage (dots, not spaces).
case "$ARCH_NAME" in
  x86_64) ASSET_ARCH=amd64 ;;
  aarch64) ASSET_ARCH=aarch64 ;;
  *) echo "Unsupported architecture: $ARCH_NAME" >&2; exit 1 ;;
esac
UPDATE_INFO="gh-releases-zsync|platzhersh|openehr-explorer|latest|openEHR.Explorer_*_${ASSET_ARCH}.AppImage.zsync"

# Tauri names the file "openEHR Explorer_<ver>_<arch>.AppImage" (with a space), but GitHub
# publishes it with dots. zsyncmake records the local file name, so repack under the
# published name or delta updates would point at a file that does not exist.
OUT="${APPIMAGE// /.}"
rm -f "$OUT.zsync"

ARCH="$ARCH_NAME" ./appimagetool --appimage-extract-and-run -u "$UPDATE_INFO" squashfs-root "$OUT"
rm -rf squashfs-root appimagetool
if [[ "$OUT" != "$APPIMAGE" ]]; then
  rm -f "$APPIMAGE" "$APPIMAGE.sig"
  APPIMAGE="$OUT"
fi

# appimagetool silently skips the .zsync file when zsyncmake is missing.
if [[ ! -f "$APPIMAGE.zsync" ]]; then
  echo "Expected $APPIMAGE.zsync was not generated (is zsyncmake installed?)" >&2
  exit 1
fi

if [[ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
  rm -f "$APPIMAGE.sig"
  (cd - >/dev/null && npx tauri signer sign "$DIR/$APPIMAGE")
fi
