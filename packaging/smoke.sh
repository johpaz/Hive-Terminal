#!/usr/bin/env bash
# Comprueba que el ejecutable arranca en este sistema (bibliotecas incluidas) sin abrir ventana:
# le habla por MCP, como un agente. Uso: packaging/smoke.sh <ejecutable>
set -euo pipefail
reply="$(printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | "$1" --mcp)"
case "$reply" in
  *'"name":"navegador"'*) echo "Arranca: $1" ;;
  *) echo "El ejecutable no respondió: $1 ($reply)" >&2; exit 1 ;;
esac
