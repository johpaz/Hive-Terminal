#!/usr/bin/env bash
# Empaqueta la app para Windows desde Git Bash: instalador .exe (NSIS) y .msi (WiX 5).
# Uso: packaging/windows/package.sh [carpeta-salida]
# Necesita cargo, makensis y wix (`dotnet tool install --global wix --version 5.0.2`).
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-dist}"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
case "$VERSION" in *[!0-9.]*) echo "La versión $VERSION no es numérica: el MSI no la admite" >&2; exit 1 ;; esac

cargo build --locked --release
mkdir -p "$OUT"
STAGE="$(mktemp -d "$OUT/stage.XXXXXXXX")"
trap 'rm -rf -- "${STAGE:?}"' EXIT
cp target/release/terminal.exe "$STAGE/terminal-gpui.exe"
cp assets/terminal-gpui.ico "$STAGE/"
packaging/smoke.sh "$STAGE/terminal-gpui.exe"

abs() { cygpath -w "$(realpath "$1")"; }
NAME="terminal-gpui_${VERSION}_windows-x64"
# -D y no /D: Git Bash convierte en ruta un argumento que empieza por «/».
makensis -V2 -INPUTCHARSET UTF8 "-DVERSION=$VERSION" "-DSTAGE=$(abs "$STAGE")" \
  "-DOUT=$(abs "$OUT")\\$NAME-setup.exe" "$(abs packaging/windows/installer.nsi)"
wix build -arch x64 -pdbtype none -d "Version=$VERSION" -d "Stage=$(abs "$STAGE")" \
  -o "$(abs "$OUT")\\$NAME.msi" "$(abs packaging/windows/terminal-gpui.wxs)"
echo "Listo en $OUT:"
ls -1 "$OUT"
