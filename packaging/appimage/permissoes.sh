#!/bin/sh
# Acesso aos aparelhos para a instalação sem gerenciador de pacotes (REF-089).
#
#   permissoes.sh           instala ou atualiza (root)
#   permissoes.sh remover   desfaz (root)
#
# Instala em /etc e /var/lib, que são graváveis também nas distribuições com
# /usr só de leitura. Mesmas regras e mesmo auxiliar do pacote do Arch.
# Nada aqui adiciona usuários ao grupo alloy-hid nem altera nós já criados.
set -eu

here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)

[ "$(id -u)" = 0 ] || {
  echo 'permissoes.sh: precisa de administrador.' >&2
  exit 1
}
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH
umask 022

reload() {
  # Sem o udev rodando, as regras valem na próxima inicialização.
  udevadm control --reload 2>/dev/null || :
}

if [ "${1:-}" = remover ]; then
  rm -f /etc/udev/rules.d/70-alloy-engine.rules \
    /etc/udev/rules.d/71-alloy-engine-vata.rules \
    /etc/udev/rules.d/72-alloy-engine-dex.rules \
    /etc/sysusers.d/alloy-hid.conf /etc/tmpfiles.d/alloy-hid.conf \
    /var/lib/alloy-engine/alloy-hid-helper /var/lib/alloy-engine/.novo \
    /var/lib/alloy-engine/permissions.id
  [ ! -d /var/lib/alloy-engine ] || rmdir /var/lib/alloy-engine
  reload
  # O grupo e /run/alloy-hid ficam: guardam bloqueios de segurança do teclado.
  exit 0
fi

mkdir -p /var/lib/alloy-engine /etc/udev/rules.d /etc/sysusers.d /etc/tmpfiles.d
chown root:root /var/lib/alloy-engine
chmod 755 /var/lib/alloy-engine
# Sem identidade enquanto muda: uma instalação cortada no meio se repete.
rm -f /var/lib/alloy-engine/permissions.id

for rule in 70-alloy-engine 71-alloy-engine-vata 72-alloy-engine-dex; do
  install -m 644 -o root -g root "$here/$rule.rules" "/etc/udev/rules.d/$rule.rules"
done
install -m 644 -o root -g root "$here/alloy-hid.sysusers" /etc/sysusers.d/alloy-hid.conf
install -m 644 -o root -g root "$here/alloy-hid.tmpfiles" /etc/tmpfiles.d/alloy-hid.conf

if ! getent group alloy-hid >/dev/null; then
  if command -v systemd-sysusers >/dev/null 2>&1; then
    systemd-sysusers alloy-hid.conf
  else
    groupadd --system alloy-hid
  fi
fi
if command -v systemd-tmpfiles >/dev/null 2>&1; then
  systemd-tmpfiles --create alloy-hid.conf
fi

# Entra pronto no lugar: nunca existe com grupo ou modo pela metade.
install -m 755 -o root -g root "$here/alloy-hid-helper" /var/lib/alloy-engine/.novo
chgrp alloy-hid /var/lib/alloy-engine/.novo
chmod 2755 /var/lib/alloy-engine/.novo
mv -f /var/lib/alloy-engine/.novo /var/lib/alloy-engine/alloy-hid-helper
# SELinux: rótulo padrão da pasta.
if command -v restorecon >/dev/null 2>&1; then
  restorecon -R /var/lib/alloy-engine 2>/dev/null || :
fi

reload
install -m 644 -o root -g root "$here/permissions.id" /var/lib/alloy-engine/permissions.id

members=$(getent group alloy-hid | cut -d: -f4)
if [ -n "$members" ]; then
  echo "ATENÇÃO: o grupo alloy-hid tem membros ($members)." >&2
  echo 'Ele lê a digitação do VATA PRO e deve ficar vazio.' >&2
fi
