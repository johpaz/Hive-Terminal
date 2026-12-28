#!/usr/bin/env bash
# Empaqueta la app para macOS: Terminal GPUI.app dentro de un .dmg. Uso: packaging/macos/package.sh [carpeta-salida]
# Sin certificado de Apple: la firma es local y macOS pide confirmar la primera apertura (ver README).
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-dist}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="$(uname -m)"
export MACOSX_DEPLOYMENT_TARGET=12.0

cargo build --locked --release
mkdir -p "$OUT"
WORK="$(mktemp -d "$OUT/work.XXXXXXXX")"
trap 'rm -rf -- "${WORK:?}"' EXIT
STAGE="$WORK/dmg"
APP="$STAGE/Terminal GPUI.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m755 target/release/terminal "$APP/Contents/MacOS/terminal-gpui"

ICONSET="$WORK/icon.iconset"
mkdir -p "$ICONSET"
for s in 16 32 128 256; do
  sips -z $s $s assets/terminal-gpui.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) assets/terminal-gpui.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/terminal-gpui.icns"

# NSAppTransportSecurity: sin esto el navegador integrado rechaza los servidores http, como localhost.
cat > "$APP/Contents/Info.plist" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Terminal GPUI</string>
  <key>CFBundleDisplayName</key><string>Terminal GPUI</string>
  <key>CFBundleIdentifier</key><string>io.github.johnpaez.TerminalGPUI</string>
  <key>CFBundleExecutable</key><string>terminal-gpui</string>
  <key>CFBundleIconFile</key><string>terminal-gpui</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleDevelopmentRegion</key><string>es</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSAppTransportSecurity</key><dict><key>NSAllowsArbitraryLoads</key><true/></dict>
</dict></plist>
PL
plutil -lint "$APP/Contents/Info.plist"
# Sin firma, aunque sea local, los binarios arm64 no arrancan.
codesign --force --sign - "$APP"
codesign --verify --strict "$APP"
packaging/smoke.sh "$APP/Contents/MacOS/terminal-gpui"

DMG="$OUT/terminal-gpui_${VERSION}_macos-${ARCH}.dmg"
ln -s /Applications "$STAGE/Applications"
# Tamaño fijo y HFS+: el cálculo automático de hdiutil se queda corto en CI («No space left on device»).
SIZE_MB=$(($(du -sm "$STAGE" | cut -f1) * 13 / 10 + 64))
for attempt in 1 2 3; do
  # -ov reemplaza lo que dejó un intento anterior.
  hdiutil create -volname "Terminal GPUI" -srcfolder "$STAGE" -fs HFS+ -size "${SIZE_MB}m" -ov -format UDZO "$DMG" && break
  [ "$attempt" -lt 3 ] || { echo "No se pudo crear el .dmg" >&2; exit 1; }
  echo "hdiutil falló (intento $attempt), se reintenta" >&2
  sleep 5
done
echo "Listo: $DMG"
