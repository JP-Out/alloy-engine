#!/bin/sh
# Baixa o código-fonte das bibliotecas do Ubuntu que vão no AppImage, nas
# versões exatas de FONTES.txt, e o do início dele (type2-runtime, libfuse e
# squashfuse), para publicar junto da release (REF-089).
#
#   packaging/appimage/fontes.sh <FONTES.txt> <saída.tar>
#
# Precisa dos repositórios de fontes ligados (deb-src). A assinatura e os
# hashes são conferidos pelo apt.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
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
# As do início do AppImage, com as somas de runtime.txt.
mkdir "$work/fontes/appimage-runtime"
for name in $(sed -n '/^#/d; /^runtime /d; s/ .*//p' "$here/runtime.txt"); do
  sh "$here/baixar.sh" "$name" "$work/fontes/appimage-runtime/$name"
done
tar --sort=name --owner=0 --group=0 --numeric-owner -cf "$output" -C "$work" fontes
