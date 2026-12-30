#!/bin/sh
# Identidade do que o root instala: muda só quando muda o acesso aos aparelhos,
# e é ela que decide se uma atualização pede a senha (REF-089). Vem das fontes,
# não do binário, que muda a cada compilação.
set -eu
cd "$(dirname "$0")/../.."
{
  cat packaging/appimage/permissoes.sh packaging/arch/70-alloy-engine.rules \
    packaging/vata-helper/71-alloy-engine-vata.rules \
    packaging/vata-helper/alloy-hid.sysusers packaging/vata-helper/alloy-hid.tmpfiles \
    packaging/logitech-dex/72-alloy-engine-dex.rules
  find crates/alloy-hid-helper/src crates/alloy-core/src/vata crates/alloy-core/src/vata.rs \
    -type f -name '*.rs' | LC_ALL=C sort | xargs cat
} | sha256sum | cut -c1-16
