#!/bin/sh
# Baixa o código-fonte das bibliotecas do Ubuntu que vão no AppImage, nas
# versões exatas de FONTES.txt, para publicar junto da release (REF-089).
#
#   packaging/appimage/fontes.sh <FONTES.txt> <saída.tar>
#
# Precisa dos repositórios de fontes ligados (deb-src). A assinatura e os
# hashes são conferidos pelo apt.
set -eu
list=$(readlink -f "$1")
mkdir -p "$(dirname "$2")"
output=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir "$work/fontes"
cp "$list" "$work/fontes/FONTES.txt"

sed -n 's|.*/+source/\([^/]*\)/\(.*\)$|\1=\2|p' "$list" | sort -u >"$work/lista"
[ -s "$work/lista" ] || {
  echo 'Nenhuma fonte em FONTES.txt.' >&2
  exit 1
}
(cd "$work/fontes" && xargs apt-get source -qq --download-only --only-source <"$work/lista")
# Uma descrição (.dsc) por fonte: nenhuma pode faltar.
expected=$(wc -l <"$work/lista")
found=$(find "$work/fontes" -name '*.dsc' | wc -l)
if [ "$found" -ne "$expected" ]; then
  echo "Fontes incompletas: $found de $expected." >&2
  exit 1
fi
tar --sort=name --owner=0 --group=0 --numeric-owner -cf "$output" -C "$work" fontes
