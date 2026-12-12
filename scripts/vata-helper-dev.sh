#!/usr/bin/bash
# Instalação de bancada do auxiliar alloy-hid-helper para o canal Dev (07.5).
#
#   status                      somente leitura, sem root
#   install <binário>           exige root (lxsudo) e autorização específica
#   uninstall                   exige root (lxsudo)
#
# `install` não reaplica regras a dispositivos já conectados: a regra udev
# passa a valer no próximo evento do nó. Reaplicá-la ao hidraw do VATA (por
# `udevadm trigger` dirigido ao nó ou reconexão) é um passo separado, com
# autorização própria. Nada aqui adiciona usuários ao grupo alloy-hid.
set -euo pipefail
umask 022

readonly LIB=/usr/local/lib/alloy-engine
readonly HELPER=$LIB/alloy-hid-helper
readonly SYSUSERS=/etc/sysusers.d/alloy-hid.conf
readonly TMPFILES=/etc/tmpfiles.d/alloy-hid.conf
readonly RULE=/etc/udev/rules.d/71-alloy-engine-vata.rules
readonly STATE=/run/alloy-hid
readonly SOURCE=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)/packaging/vata-helper

require_root() {
  [[ $(id -u) -eq 0 ]] || { echo "Execute com lxsudo." >&2; exit 2; }
}

status() {
  local path
  for path in "$HELPER" "$SYSUSERS" "$TMPFILES" "$RULE" "$STATE" \
    "$STATE/vata.state" "$STATE/vata.journal"; do
    if [[ -e $path ]]; then
      stat -c '%A %U:%G %n' "$path"
    else
      echo "ausente $path"
    fi
  done
  getent group alloy-hid || echo "ausente grupo alloy-hid"
  local members
  members=$(getent group alloy-hid | cut -d: -f4 || true)
  [[ -z $members ]] || echo "ATENÇÃO: o grupo alloy-hid tem membros: $members"
  local node
  for node in /sys/class/hidraw/hidraw*; do
    local props
    props=$(udevadm info --query=property "$node" 2>/dev/null || true)
    if grep -q '^ID_VENDOR_ID=0c45$' <<<"$props" && grep -q '^ID_MODEL_ID=5004$' <<<"$props"; then
      stat -c '%A %U:%G %n' "/dev/${node##*/}"
      grep '^ID_USB_INTERFACE_NUM=' <<<"$props" || true
      getfacl -p "/dev/${node##*/}" 2>/dev/null | grep -v '^#' || true
    fi
  done
}

install_helper() {
  require_root
  local binary=${1:?informe o binário compilado (target/release/alloy-hid-helper)}
  [[ -f $binary && ! -L $binary ]] || { echo "Binário inválido: $binary" >&2; exit 2; }
  install -Dm644 "$SOURCE/alloy-hid.sysusers" "$SYSUSERS"
  systemd-sysusers "$SYSUSERS"
  install -Dm644 "$SOURCE/alloy-hid.tmpfiles" "$TMPFILES"
  systemd-tmpfiles --create "$TMPFILES"
  install -d -m755 -o root -g root "$LIB"
  # Cópia temporária no mesmo diretório e troca atômica: nunca um binário
  # setgid parcialmente escrito.
  local staged
  staged=$(mktemp "$LIB/.alloy-hid-helper.XXXXXX")
  install -m0755 -o root -g root "$binary" "$staged"
  chgrp alloy-hid "$staged"
  chmod 2755 "$staged"
  mv -f "$staged" "$HELPER"
  install -Dm644 "$SOURCE/71-alloy-engine-vata.rules" "$RULE"
  udevadm control --reload
  status
}

uninstall_helper() {
  require_root
  rm -f "$HELPER" "$RULE" "$TMPFILES" "$SYSUSERS"
  rmdir "$LIB" 2>/dev/null || true
  rm -rf "$STATE"
  udevadm control --reload
  # O grupo fica sem uso; removê-lo libera o GID. Os nós já criados voltam a
  # root:root 0600 no próximo evento udev (reconexão ou trigger dirigido).
  if getent group alloy-hid >/dev/null; then groupdel alloy-hid; fi
  status
}

case ${1:-} in
  status) status ;;
  install) install_helper "${2:-}" ;;
  uninstall) uninstall_helper ;;
  *) echo "uso: $0 status | install <binário> | uninstall" >&2; exit 2 ;;
esac
