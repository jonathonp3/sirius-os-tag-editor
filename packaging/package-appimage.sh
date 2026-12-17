#!/bin/bash
set -euo pipefail
APP=mira
ROOT=$(cd "$(dirname "$0")/.." && pwd)
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
APPDIR=$(mktemp -d)
chmod 755 "$APPDIR"
trap 'rm -rf "$APPDIR"' EXIT
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/metainfo"
install -m755 "$TARGET/release/$APP" "$APPDIR/usr/bin/$APP"
install -m644 "$ROOT/packaging/org.siriusos.Mira.desktop" "$APPDIR/usr/share/applications/org.siriusos.Mira.desktop"
install -m644 "$ROOT/packaging/org.siriusos.Mira.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/org.siriusos.Mira.svg"
install -m644 "$ROOT/packaging/org.siriusos.Mira.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/org.siriusos.Mira.png"
install -m644 "$ROOT/packaging/org.siriusos.Mira.metainfo.xml" "$APPDIR/usr/share/metainfo/org.siriusos.Mira.metainfo.xml"
cp "$APPDIR/usr/share/applications/org.siriusos.Mira.desktop" "$APPDIR/org.siriusos.Mira.desktop"
cp "$APPDIR/usr/share/icons/hicolor/scalable/apps/org.siriusos.Mira.svg" "$APPDIR/org.siriusos.Mira.svg"
cp "$APPDIR/usr/share/icons/hicolor/256x256/apps/org.siriusos.Mira.png" "$APPDIR/org.siriusos.Mira.png"
cp "$APPDIR/usr/share/icons/hicolor/256x256/apps/org.siriusos.Mira.png" "$APPDIR/.DirIcon"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE=$(dirname "$(readlink -f "$0")")
exec "$HERE/usr/bin/mira" "$@"
RUN
chmod +x "$APPDIR/AppRun"
chmod -R a+rX "$APPDIR"
TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ] || [ ! -x "$TOOL" ]; then
  TOOL="$APPDIR/appimagetool"
  curl -fsSL -o "$TOOL" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$TOOL"
fi
TOOL=$(readlink -f "$TOOL")
mkdir -p "$ROOT/dist"
(
  cd "$ROOT/dist"
  ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" -n -u "gh-releases-zsync|jonathonp3|sirius-os-tag-editor|latest|Mira-*.AppImage.zsync" "$APPDIR" "Mira-$VERSION.AppImage"
)
IMAGE="$ROOT/dist/Mira-$VERSION.AppImage"
if command -v zsyncmake >/dev/null 2>&1; then
  zsyncmake -u "gh-releases-zsync|jonathonp3|sirius-os-tag-editor|latest|Mira-*.AppImage.zsync" -o "$IMAGE.zsync" "$IMAGE"
fi
