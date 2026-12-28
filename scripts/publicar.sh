#!/usr/bin/env bash
# Prueba y publica los instaladores con GitHub Actions. Pregunta antes de subir nada.
#   scripts/publicar.sh probar   # sube la rama actual y abre un pull request: construye todo sin publicar
#   scripts/publicar.sh 0.1.0    # desde master: cambia la versión, crea el tag v0.1.0 y publica el release
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { echo "Error: $*" >&2; exit 1; }
confirm() {
  local answer
  read -r -p "$1 [s/N] " answer || true
  [[ "$answer" =~ ^[sSyY]$ ]] || fail "cancelado"
}
branch="$(git branch --show-current)"

case "${1:-}" in
probar)
  [ -n "$branch" ] && [ "$branch" != master ] || fail "cambia a una rama distinta de master"
  if [ -n "$(git status --porcelain)" ]; then
    git status --short
    confirm "¿Crear un commit con todos estos archivos?"
    git add -A
    git commit -m "${2:-feat: añade instaladores nativos para Linux, macOS y Windows}"
  fi
  confirm "¿Subir $branch a GitHub y abrir el pull request? El repositorio es público."
  git push -u origin "$branch"
  if ! gh pr view "$branch" --json url --jq .url 2>/dev/null; then
    gh pr create --base master --head "$branch" --fill
  fi
  echo "Sigue la construcción con: gh pr checks --watch"
  ;;
[0-9]*)
  version="$1"
  tag="v$version"
  # El instalador .msi solo admite versiones numéricas.
  [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "la versión debe ser como 0.1.0"
  [ "$branch" = master ] || fail "publica desde master, con el pull request ya fusionado"
  [ -z "$(git status --porcelain)" ] || fail "hay cambios sin commit"
  git fetch --quiet --tags origin
  [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/master)" ] || fail "master no coincide con origin/master: usa git pull o revisa tus commits"
  [ -f .github/workflows/release.yml ] || fail "falta el workflow: fusiona antes el pull request"
  ! git rev-parse -q --verify "refs/tags/$tag" >/dev/null || fail "el tag $tag ya existe"
  confirm "¿Publicar Terminal GPUI $tag para todo el mundo?"

  current="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
  if [ "$current" != "$version" ]; then
    sed -i "0,/^version = \".*\"/s//version = \"$version\"/" Cargo.toml
    cargo update --workspace --offline --quiet
    git commit -m "chore: versión $version" -- Cargo.toml Cargo.lock
  fi
  git tag -a "$tag" -m "Terminal GPUI $tag"
  # Juntos: o se suben el commit y el tag, o ninguno.
  git push --atomic origin master "$tag"
  echo "GitHub construye los instaladores y crea el release solo si todos salen bien."
  echo "Sigue el proceso con: gh run watch"
  ;;
*)
  sed -n '2,4s/^# \{0,1\}//p' "$0"
  exit 1
  ;;
esac
