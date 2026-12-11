#!/bin/sh
# Gera a origem identificada para o PKGBUILD: arquivo `git archive` de um commit
# ou tag, o commit completo e uma cópia do PKGBUILD com os sha256sums.
# Uso: make-source.sh [<ref>] <diretório-de-saída>
# Exige árvore rastreada limpa. Não usa rede nem credenciais.
set -eu
repo=$(git rev-parse --show-toplevel)
cd "$repo"
if [ $# -eq 2 ]; then ref=$1; out=$2; else ref=HEAD; out=$1; fi
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "árvore com alterações" >&2; exit 1; }
commit=$(git rev-parse --verify "$ref^{commit}")
ver=$(sed -n 's/^pkgver=//p' packaging/arch/PKGBUILD)
mkdir -p "$out"
tarball=alloy-engine-$ver-src.tar.gz
git archive --format=tar --prefix="alloy-engine-$ver/" "$commit" | gzip -n -9 > "$out/$tarball"
printf '%s\n' "$commit" > "$out/alloy-engine-$ver.commit"
sum1=$(sha256sum "$out/$tarball" | cut -d' ' -f1)
sum2=$(sha256sum "$out/alloy-engine-$ver.commit" | cut -d' ' -f1)
awk -v a="$sum1" -v b="$sum2" '
  /^sha256sums=/ { print "sha256sums=('"'"'" a "'"'"'"; next }
  /^            .SKIP.\)/ { print "            '"'"'" b "'"'"')"; next }
  { print }' packaging/arch/PKGBUILD > "$out/PKGBUILD"
echo "commit $commit"
echo "origem $out/$tarball ($sum1)"
