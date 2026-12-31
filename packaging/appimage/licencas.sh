#!/bin/sh
# Reúne, em <saída>, as licenças das bibliotecas do Ubuntu que o AppImage leva
# e a lista das fontes correspondentes (REF-089).
#
#   packaging/appimage/licencas.sh <AppDir> <saída>
#
# Rode no mesmo sistema que gerou o AppDir: o nome de cada arquivo diz de que
# pacote ele veio. Um arquivo sem dono interrompe a geração.
set -eu
appdir=$1
output=$2
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

dpkg-query -S '*' 2>/dev/null | grep -v '^diversion' >"$work/donos"
find "$appdir" -type f \( -name '*.so' -o -name '*.so.*' -o -name '*.typelib' \
  -o -name 'WebKit*Process' \) -exec basename {} \; | sort -u >"$work/nomes"

awk '
  NR == FNR { wanted[$0] = 1; next }
  {
    split_at = index($0, ": ")
    owners = substr($0, 1, split_at - 1)
    name = substr($0, split_at + 2)
    sub(/.*\//, "", name)
    if (name in wanted) {
      found[name] = 1
      count = split(owners, list, ", ")
      for (i = 1; i <= count; i++) print list[i] > packages
    }
  }
  END { for (name in wanted) if (!(name in found)) print name }
' packages="$work/pacotes" "$work/nomes" "$work/donos" | sort >"$work/sem-dono"
if [ -s "$work/sem-dono" ]; then
  echo 'Sem pacote de origem conhecido:' >&2
  cat "$work/sem-dono" >&2
  exit 1
fi
sort -u -o "$work/pacotes" "$work/pacotes"

mkdir -p "$output/doc" "$output/common-licenses"
# Os textos citam estes arquivos pelo caminho do Debian.
cp -L /usr/share/common-licenses/* "$output/common-licenses/"
while read -r package; do
  name=${package%%:*}
  mkdir -p "$output/doc/$name"
  cp -L "/usr/share/doc/$name/copyright" "$output/doc/$name/copyright"
done <"$work/pacotes"

{
  echo 'Bibliotecas do Ubuntu incluídas no AppImage do Alloy Engine, sem alteração'
  echo 'no código-fonte. As licenças estão em usr/share/doc/<pacote>/copyright.'
  echo 'Uma cópia do código-fonte de todas acompanha a release (…-fontes.tar).'
  echo 'Pacote, versão e onde baixar o código-fonte correspondente:'
  echo
  # shellcheck disable=SC2016 # campos do dpkg-query, não do shell
  xargs dpkg-query -W -f '${binary:Package} ${Version} https://launchpad.net/ubuntu/+source/${source:Package}/${source:Version}\n' \
    <"$work/pacotes"
  echo
  echo 'O início do arquivo é o AppImage type2-runtime, com libfuse e squashfuse. As'
  echo 'licenças estão em usr/share/doc/appimage-runtime/copyright, e as fontes, na'
  echo 'pasta appimage-runtime do mesmo tar:'
  sed -n '/^#/d; /^runtime /d; s/^\([^ ]*\) [^ ]* /\1 /p' "$(dirname "$0")/runtime.txt"
} >"$output/FONTES.txt"
