#!/bin/sh
# Assina, no computador de quem tem a chave, o que `empacotar.sh` gerou em
# outra máquina (REF-089). A chave privada não sai deste computador.
#
#   packaging/appimage/assinar.sh <pasta> <chave-privada>
#
# Confere as somas da pasta, assina o AppImage, confere a assinatura com a
# chave pública que o próprio pacote usa e completa `latest.json` e
# `SHA256SUMS`. A senha da chave é pedida no terminal, ou vem de
# TAURI_SIGNING_PRIVATE_KEY_PASSWORD. ALLOY_TAURI troca o comando do Tauri.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
key=$(readlink -f "$2")
cd "$1"
version=$(cat VERSAO)
name=Alloy-Engine-$version-x86_64.AppImage
rm -f "$name.sig" latest.json
grep -v ' latest\.json$\| .*\.sig$' SHA256SUMS >.somas
sha256sum --quiet -c .somas || {
  rm -f .somas
  echo 'assinar.sh: os arquivos não são os que foram gerados.' >&2
  exit 1
}
# Uma chave no ambiente passaria na frente da informada.
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PATH
# shellcheck disable=SC2086 # comando com argumentos
${ALLOY_TAURI:-npx tauri} signer sign -f "$key" --app-version "$version" "$PWD/$name" >/dev/null || {
  rm -f .somas
  echo 'assinar.sh: não assinou. Confira a senha da chave.' >&2
  exit 1
}
if ! node "$here/conferir-assinatura.mjs" update.pub "$name" "$name.sig"; then
  rm -f "$name.sig" .somas
  echo 'assinar.sh: esta não é a chave que o pacote espera. Nada foi assinado.' >&2
  exit 1
fi
SIG=$name.sig node -e '
  const fs = require("node:fs");
  const feed = JSON.parse(fs.readFileSync("latest.sem-assinatura.json", "utf8"));
  feed.platforms["linux-x86_64"].signature = fs.readFileSync(process.env.SIG, "utf8").trim();
  fs.writeFileSync("latest.json", JSON.stringify(feed, null, 2) + "\n");'
{
  cat .somas
  sha256sum "$name.sig" latest.json
} >SHA256SUMS
rm -f .somas
echo "Alloy $version assinado."
