#!/bin/sh
# Gera a origem identificada para o PKGBUILD: arquivo `git archive` de um commit
# ou tag, o commit completo, uma cópia do PKGBUILD com os sha256sums e o
# script de instalação do pacote.
# Uso: make-source.sh [<ref>] <diretório-de-saída>
# A receita e a versão vêm do próprio <ref>. Exige árvore rastreada limpa. Não usa rede nem credenciais.
set -eu
repo=$(git rev-parse --show-toplevel)
cd "$repo"
if [ $# -eq 2 ]; then ref=$1; out=$2; else ref=HEAD; out=$1; fi
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "árvore com alterações" >&2; exit 1; }
commit=$(git rev-parse --verify "$ref^{commit}")
pkgbuild=$(git show "$commit:packaging/arch/PKGBUILD")  # receita do próprio commit, não do checkout
ver=$(printf '%s\n' "$pkgbuild" | sed -n 's/^pkgver=//p')
mkdir -p "$out"
printf '%s\n' "$pkgbuild" > "$out/PKGBUILD.orig"
# Script de instalação referenciado por `install=`, também do próprio commit.
if git cat-file -e "$commit:packaging/arch/alloy-engine.install" 2>/dev/null; then
  git show "$commit:packaging/arch/alloy-engine.install" > "$out/alloy-engine.install"
fi
tarball=alloy-engine-$ver-src.tar.gz
git archive --format=tar --prefix="alloy-engine-$ver/" "$commit" | gzip -n -9 > "$out/$tarball"
printf '%s\n' "$commit" > "$out/alloy-engine-$ver.commit"
sum1=$(sha256sum "$out/$tarball" | cut -d' ' -f1)
sum2=$(sha256sum "$out/alloy-engine-$ver.commit" | cut -d' ' -f1)
awk -v a="$sum1" -v b="$sum2" '
  /^sha256sums=/ { print "sha256sums=('"'"'" a "'"'"'"; next }
  /^            .SKIP.\)/ { print "            '"'"'" b "'"'"')"; next }
  { print }' "$out/PKGBUILD.orig" > "$out/PKGBUILD"
rm "$out/PKGBUILD.orig"
echo "commit $commit"
echo "origem $out/$tarball ($sum1)"
