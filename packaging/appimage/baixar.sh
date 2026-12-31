#!/bin/sh
# Baixa um item de runtime.txt e só o entrega se a soma conferir (REF-089).
#
#   packaging/appimage/baixar.sh <nome> <destino>
set -eu
line=$(grep "^$1 " "$(dirname "$0")/runtime.txt") || {
  echo "baixar.sh: $1 não está em runtime.txt." >&2
  exit 1
}
# shellcheck disable=SC2086 # nome, soma e endereço, separados por espaço
set -- $line "$2"
curl -fsSL --retry 3 -o "$4.parcial" "$3"
if ! printf '%s  %s\n' "$2" "$4.parcial" | sha256sum -c >/dev/null 2>&1; then
  rm -f "$4.parcial"
  echo "baixar.sh: $1 mudou na origem; a soma não confere." >&2
  exit 1
fi
mv -f "$4.parcial" "$4"
