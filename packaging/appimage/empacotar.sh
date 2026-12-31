#!/bin/sh
# Gera, em <saída>, o que uma release leva para a instalação sem gerenciador de
# pacotes (REF-089), ainda sem assinatura: o AppImage, `instalar.sh`, a lista
# das fontes e o modelo de `latest.json`. `assinar.sh` termina a pasta no
# computador de quem tem a chave privada, que nunca vem para cá.
#
#   packaging/appimage/empacotar.sh <saída> <novidades-pt> <novidades-en>
#
# Rode no Ubuntu 24.04 (glibc 2.39), com as dependências de
# docs/DESENVOLVIMENTO.md. As
# novidades são arquivos de texto com até três linhas.
set -eu
mkdir -p "$1"
output=$(cd "$1" && pwd)
notes=$(readlink -f "$2")
notes_en=$(readlink -f "$3")
cd "$(dirname "$0")/../.."
if [ ! -s packaging/appimage/update.pub ] && [ -z "${ALLOY_UPDATE_PUBKEY:-}" ]; then
  echo 'Falta a chave pública em packaging/appimage/update.pub.' >&2
  exit 1
fi

version=$(node -p 'require("./package.json").version')
target=${CARGO_TARGET_DIR:-$PWD/target}
export CARGO_TARGET_DIR="$target"
stage=$(mktemp -d)
trap 'rm -rf "${stage:?}"' EXIT
# Runtime de versão fixa: sem isto, a ferramenta baixaria o mais recente, e as
# fontes publicadas poderiam não ser as dele.
sh packaging/appimage/baixar.sh runtime "$stage.runtime"
trap 'rm -rf "${stage:?}" "${stage:?}.runtime"' EXIT
export LDAI_RUNTIME_FILE="$stage.runtime"

cargo build --release --locked -p alloy-hid-helper
install -m 755 "$target/release/alloy-hid-helper" packaging/appimage/permissoes.sh "$stage/"
install -m 644 packaging/appimage/alloy-engine.sh packaging/arch/70-alloy-engine.rules \
  packaging/arch/com.alloyengine.desktop.desktop packaging/arch/NOTICE \
  packaging/vata-helper/71-alloy-engine-vata.rules packaging/vata-helper/alloy-hid.sysusers \
  packaging/vata-helper/alloy-hid.tmpfiles \
  packaging/logitech-dex/72-alloy-engine-dex.rules "$stage/"
printf '%s\n' "$version" >"$stage/version"
sh packaging/appimage/permissoes-id.sh >"$stage/permissions.id"
for size in packaging/arch/icons/*/; do
  name=$(basename "$size")
  mkdir -p "$stage/icons/$name/apps"
  cp "$size"com.alloyengine.desktop.* "$stage/icons/$name/apps/"
done

# Licença do projeto e das dependências do código, quando existirem na raiz.
mkdir -p "$stage/licencas/doc/alloy-engine"
for file in LICENSE THIRD_PARTY_LICENSES.txt; do
  if [ -f "$file" ]; then install -m 644 "$file" "$stage/licencas/doc/alloy-engine/"; fi
done
mkdir -p "$stage/licencas/doc/appimage-runtime"
install -m 644 packaging/appimage/runtime-licencas.txt \
  "$stage/licencas/doc/appimage-runtime/copyright"

# As partes do Alloy vão para /usr/lib/alloy-engine, e as licenças para /usr/share.
bundle() {
  config=$(STAGE=$stage node -e '
    const fs = require("node:fs"), path = require("node:path"), files = {};
    const walk = (directory) => {
      for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
        const file = path.join(directory, entry.name);
        const name = path.relative(process.env.STAGE, file);
        if (entry.isDirectory()) walk(file);
        else if (name.startsWith("licencas/")) files["/usr/share/" + name.slice(9)] = file;
        else files["/usr/lib/alloy-engine/" + name] = file;
      }
    };
    walk(process.env.STAGE);
    console.log(JSON.stringify({
      bundle: { active: true, targets: ["appimage"], linux: { appimage: { files } } },
    }));')
  APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=true \
    npx tauri bundle --bundles appimage --config "$config"
}

npx tauri build --no-bundle -- --locked
# O primeiro pacote mostra que bibliotecas entram; o segundo leva as licenças.
bundle
built=$target/release/bundle/appimage
sh packaging/appimage/licencas.sh "$built/Alloy Engine.AppDir" "$stage/licencas"
mv "$stage/licencas/FONTES.txt" "$stage/licencas/doc/alloy-engine/FONTES.txt"
bundle

name=Alloy-Engine-$version-x86_64.AppImage
cp "$built/Alloy Engine_${version}_amd64.AppImage" "$output/$name"
cp "$stage/licencas/doc/alloy-engine/FONTES.txt" "$output/FONTES.txt"
# O pacote tem de começar pelo runtime escolhido. A ferramenta preenche uma
# área reservada dele com o resumo do conteúdo: o tamanho e o resto não mudam.
offset=$("$output/$name" --appimage-offset)
if [ "$offset" -ne "$(stat -c %s "$stage.runtime")" ] ||
  [ "$(cmp -ln "$offset" "$stage.runtime" "$output/$name" | wc -l)" -gt 32 ]; then
  echo 'O pacote não usa o runtime de runtime.txt.' >&2
  exit 1
fi
sum=$(sha256sum "$output/$name" | cut -d' ' -f1)
sed "s/@VERSAO@/$version/; s/@SOMA@/$sum/" packaging/appimage/instalar.sh >"$output/instalar.sh"
printf '%s\n' "$version" >"$output/VERSAO"
if [ -n "${ALLOY_UPDATE_PUBKEY:-}" ]; then
  printf '%s\n' "$ALLOY_UPDATE_PUBKEY" >"$output/update.pub"
else
  cp packaging/appimage/update.pub "$output/update.pub"
fi
VERSION=$version NAME=$name NOTES=$notes NOTES_EN=$notes_en \
  BASE=${ALLOY_ORIGEM:-https://github.com/JP-Out/alloy-engine/releases/download/v$version} \
  node -e '
  const read = (name) => require("node:fs").readFileSync(process.env[name], "utf8").trim();
  const url = `${process.env.BASE}/${process.env.NAME}`;
  console.log(JSON.stringify({
    version: process.env.VERSION,
    notes: read("NOTES"),
    notes_en: read("NOTES_EN"),
    pub_date: new Date().toISOString(),
    platforms: { "linux-x86_64": { signature: "", url } },
  }, null, 2));' >"$output/latest.sem-assinatura.json"
cd "$output"
sha256sum "$name" instalar.sh FONTES.txt VERSAO update.pub latest.sem-assinatura.json >SHA256SUMS
cat SHA256SUMS
