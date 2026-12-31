#!/usr/bin/env bash
# Empaqueta la app para Linux como un AppImage: se descarga, se marca como ejecutable y se abre.
# Uso: packaging/linux/appimage.sh [carpeta-salida]
#
# Usa GTK 3 y WebKitGTK 4.1 de la distribución: WebKit abre procesos auxiliares con rutas fijas del sistema y no
# funciona copiado dentro de un AppImage. AppRun avisa si faltan.
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-dist}"
APP_ID=io.github.johnpaez.TerminalGPUI
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
TARGET="${CARGO_TARGET_DIR:-target}"
# Versiones fijas y verificadas de appimagetool y del runtime, en lugar de la etiqueta móvil «continuous».
TOOL_VERSION=1.9.1
RT_VERSION=20251108
case "$(uname -m)" in
  x86_64) ARCH=x86_64; TOOL_SHA=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0; RT_SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64 | arm64) ARCH=aarch64; TOOL_SHA=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158; RT_SHA=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  *) echo "Arquitectura no soportada: $(uname -m)" >&2; exit 1 ;;
esac

TOOLS="$TARGET/tools"
mkdir -p "$TOOLS" "$OUT"
# fetch <archivo> <sha256> <url>
fetch() {
  [ ! -f "$1" ] || return 0
  curl -fsSL --retry 5 --retry-delay 5 --retry-all-errors -o "$1.part" "$3"
  echo "$2  $1.part" | sha256sum -c - >/dev/null || { echo "La suma SHA-256 no coincide: $3" >&2; exit 1; }
  chmod +x "$1.part"
  mv "$1.part" "$1"
}
TOOL="$TOOLS/appimagetool-$TOOL_VERSION-$ARCH.AppImage"
RUNTIME="$TOOLS/runtime-$RT_VERSION-$ARCH"
fetch "$TOOL" "$TOOL_SHA" "https://github.com/AppImage/appimagetool/releases/download/$TOOL_VERSION/appimagetool-$ARCH.AppImage"
fetch "$RUNTIME" "$RT_SHA" "https://github.com/AppImage/type2-runtime/releases/download/$RT_VERSION/runtime-$ARCH"

cargo build --locked --release
APPDIR="$(mktemp -d "$OUT/AppDir.XXXXXXXX")"
trap 'rm -rf -- "${APPDIR:?}"' EXIT
chmod 755 "$APPDIR"
install -Dm755 "$TARGET/release/terminal" "$APPDIR/usr/bin/terminal-gpui"
install -Dm644 assets/terminal-gpui.png "$APPDIR/$APP_ID.png"
ln -s "$APP_ID.png" "$APPDIR/.DirIcon"
cat > "$APPDIR/$APP_ID.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Terminal GPUI
GenericName=Terminal de desarrollo
Comment=Programa con agentes, editor, Git y navegador integrado
Exec=terminal-gpui
Icon=$APP_ID
StartupWMClass=$APP_ID
Terminal=false
Categories=Development;IDE;
Keywords=terminal;GPUI;Claude;Codex;HiveCode;OpenCode;Kimi;Antigravity;Git;
DESKTOP
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
bin="$(dirname "$(readlink -f "$0")")/usr/bin/terminal-gpui"
missing="$(ldd "$bin" 2>/dev/null | awk '/not found/ {print $1}' | sort -u)"
if [ -n "$missing" ]; then
  text="Terminal GPUI necesita GTK 3 y WebKitGTK 4.1.

Fedora: sudo dnf install webkit2gtk4.1 gtk3 zenity
Ubuntu o Debian: sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 zenity
Arch: sudo pacman -S webkit2gtk-4.1 gtk3 zenity

Faltan: $(echo $missing)"
  echo "$text" >&2
  zenity --error --no-markup --text="$text" 2>/dev/null
  exit 1
fi
exec "$bin" "$@"
RUN
chmod +x "$APPDIR/AppRun"
desktop-file-validate "$APPDIR/$APP_ID.desktop"
packaging/smoke.sh "$APPDIR/AppRun"

FILE="$OUT/terminal-gpui_${VERSION}_linux-${ARCH}.AppImage"
# Los servidores de CI no traen FUSE.
export APPIMAGE_EXTRACT_AND_RUN=1
ARCH="$ARCH" "$TOOL" --no-appstream --runtime-file "$RUNTIME" "$APPDIR" "$FILE" >/dev/null
chmod +x "$FILE"
packaging/smoke.sh "$FILE"
echo "Listo: $FILE"
