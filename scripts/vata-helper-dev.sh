#!/usr/bin/bash
# Instalação de bancada do auxiliar alloy-hid-helper para o canal Dev (07.5,
# transição para o pacote na 07.6).
#
#   status                      somente leitura, sem root
#   install <binário>           exige root (lxsudo) e autorização específica
#   adopt                       exige root (lxsudo): com o pacote instalado,
#                               remove as cópias de /etc idênticas às do pacote
#   uninstall                   exige root (lxsudo)
#
# Com o pacote alloy-engine >= 0.2.0 instalado, grupo, tmpfiles e regra udev
# são do pacote: `install` só troca o auxiliar do Dev e `adopt` retira as
# cópias de /etc, que mascarariam as do pacote. Nenhum comando apaga
# /run/alloy-hid: a trava, os limites e os bloqueios do auxiliar (quarentenas)
# são compartilhados pelos dois canais e só somem no boot.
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
# Arquivos do pacote (07.6).
readonly PKG_HELPER=/usr/lib/alloy-engine/alloy-hid-helper
readonly PKG_SYSUSERS=/usr/lib/sysusers.d/alloy-hid.conf
readonly PKG_TMPFILES=/usr/lib/tmpfiles.d/alloy-hid.conf
readonly PKG_RULE=/usr/lib/udev/rules.d/71-alloy-engine-vata.rules
# Versão do protocolo do auxiliar (alloy_core::vata::wire::VERSION).
readonly PROTOCOL=2

packaged() {
  [[ -e $PKG_SYSUSERS && -e $PKG_TMPFILES && -e $PKG_RULE ]]
}

# Protocolo de um auxiliar pela primeira linha de recusa, sem privilégio:
# `no_new_privs` anula o setgid e, como root, a sondagem roda como nobody sem
# grupos suplementares. Sem privilégio, o auxiliar recusa com `environment`
# antes de ler argumentos, sessão, estado ou dispositivo, e a linha traz a
# versão do protocolo.
protocol() {
  local -a drop=(setpriv --no-new-privs)
  [[ $(id -u) -ne 0 ]] || drop+=(--reuid=65534 --regid=65534 --clear-groups)
  "${drop[@]}" env -i "$1" </dev/null 2>/dev/null |
    sed -n '1s/^{"version":\([0-9]*\),"result":"refused",.*/\1/p'
}

# Usuários do grupo alloy-hid, como membros ou como grupo primário. Ele lê a
# digitação do VATA PRO e precisa ficar vazio.
group_users() {
  local gid
  gid=$(getent group alloy-hid | cut -d: -f3) || return 0
  { getent group alloy-hid | cut -d: -f4 | tr ',' '\n'
    getent passwd | awk -F: -v gid="$gid" '$4 == gid { print $1 }'
  } | sed '/^$/d' | sort -u | paste -sd, -
}

require_empty_group() {
  local users
  users=$(group_users)
  [[ -z $users ]] || { echo "O grupo alloy-hid tem usuários ($users): nada alterado." >&2; exit 2; }
}

# O grupo continua associado a registros de segurança enquanto existir
# /run/alloy-hid (bloqueios, limites e diário do auxiliar, até o boot) ou um
# nó com esse grupo (até a reconexão). Removê-lo deixaria o GID órfão nesses
# arquivos, e um grupo futuro com o mesmo GID herdaria o acesso.
group_in_use() {
  [[ -e $STATE ]] && return 0
  [[ -n $(find /dev -maxdepth 1 -name 'hidraw*' -group alloy-hid -print -quit 2>/dev/null) ]]
}

require_root() {
  [[ $(id -u) -eq 0 ]] || { echo "Execute com lxsudo." >&2; exit 2; }
}

status() {
  local path
  for path in "$HELPER" "$SYSUSERS" "$TMPFILES" "$RULE" \
    "$PKG_HELPER" "$PKG_SYSUSERS" "$PKG_TMPFILES" "$PKG_RULE" "$STATE"; do
    if [[ -e $path ]]; then
      stat -c '%A %U:%G %n' "$path"
    else
      echo "ausente $path"
    fi
  done
  # O conteúdo de /run/alloy-hid só é visível para root e para o grupo. Como
  # root, só a identidade dos arquivos (preservação entre passos), nunca o
  # conteúdo.
  if [[ $(id -u) -eq 0 ]]; then
    for path in "$STATE/vata.state" "$STATE/vata.journal"; do
      [[ -e $path ]] && stat -c 'inode %i, %s bytes, %y %n' "$path"
    done
  fi
  for path in "$HELPER" "$PKG_HELPER"; do
    [[ -x $path ]] && echo "protocolo $(protocol "$path" || true) $path"
  done
  if packaged; then
    for path in "$SYSUSERS" "$TMPFILES" "$RULE"; do
      [[ -e $path ]] && echo "ATENÇÃO: $path mascara o arquivo do pacote (use adopt)"
    done
  fi
  getent group alloy-hid || echo "ausente grupo alloy-hid"
  local users
  users=$(group_users)
  if [[ -n $users ]]; then
    echo "ATENÇÃO: o grupo alloy-hid tem usuários: $users"
  elif getent group alloy-hid >/dev/null; then
    echo "grupo alloy-hid sem membros e sem usuários com ele como primário"
  fi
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
  require_empty_group
  echo "== antes"; status; echo "== depois"
  if packaged; then
    # Grupo, estado e regra são do pacote: nada vai para /etc.
    systemd-sysusers alloy-hid.conf
    systemd-tmpfiles --create alloy-hid.conf
  else
    install -Dm644 "$SOURCE/alloy-hid.sysusers" "$SYSUSERS"
    systemd-sysusers "$SYSUSERS"
    install -Dm644 "$SOURCE/alloy-hid.tmpfiles" "$TMPFILES"
    systemd-tmpfiles --create "$TMPFILES"
  fi
  install -d -m755 -o root -g root "$LIB"
  # Cópia temporária no mesmo diretório e troca atômica: nunca um binário
  # setgid parcialmente escrito.
  local staged
  staged=$(mktemp "$LIB/.alloy-hid-helper.XXXXXX")
  install -m0755 -o root -g root "$binary" "$staged"
  # Só um auxiliar do protocolo atual substitui o instalado: um binário antigo
  # nunca volta a ser executável com setgid. A cópia já é do root.
  local found
  found=$(protocol "$staged" || true)
  if [[ $found != "$PROTOCOL" ]]; then
    rm -f "$staged"
    echo "Auxiliar com protocolo '${found:-desconhecido}', esperado $PROTOCOL: nada instalado." >&2
    exit 2
  fi
  chgrp alloy-hid "$staged"
  chmod 2755 "$staged"
  mv -f "$staged" "$HELPER"
  if ! packaged; then
    install -Dm644 "$SOURCE/71-alloy-engine-vata.rules" "$RULE"
    udevadm control --reload
  fi
  status
}

# Retira as cópias de /etc depois de instalar o pacote. Só apaga uma cópia
# idêntica à do pacote; uma divergente fica e é informada.
adopt_package() {
  require_root
  packaged || { echo "Pacote alloy-engine >= 0.2.0 não instalado." >&2; exit 2; }
  require_empty_group
  echo "== antes"; status; echo "== depois"
  local pair etc pkg changed=0
  for pair in "$SYSUSERS:$PKG_SYSUSERS" "$TMPFILES:$PKG_TMPFILES" "$RULE:$PKG_RULE"; do
    etc=${pair%%:*} pkg=${pair#*:}
    [[ -e $etc ]] || continue
    if cmp -s "$etc" "$pkg"; then
      rm -f "$etc"
      changed=1
    else
      echo "ATENÇÃO: $etc difere de $pkg e foi mantido." >&2
    fi
  done
  # A regra do pacote tem o mesmo conteúdo: os nós atuais não mudam.
  [[ $changed -eq 0 ]] || udevadm control --reload
  status
}

uninstall_helper() {
  require_root
  rm -f "$HELPER" "$RULE" "$TMPFILES" "$SYSUSERS"
  rmdir "$LIB" 2>/dev/null || true
  udevadm control --reload
  # /run/alloy-hid fica: apagá-lo liberaria os bloqueios do auxiliar. Ele some
  # no boot. Com o pacote instalado, o grupo, o estado e a regra são dele.
  # Sem o pacote, o grupo só sai quando nada mais o referencia (group_in_use):
  # depois do boot e com o teclado reconectado sem a regra.
  if getent group alloy-hid >/dev/null; then
    if packaged || [[ -e $PKG_HELPER ]]; then
      echo "Grupo alloy-hid mantido: pertence ao pacote."
    elif group_in_use; then
      echo "Grupo alloy-hid mantido: /run/alloy-hid ou um hidraw ainda o usam."
    else
      groupdel alloy-hid
    fi
  fi
  status
}

case ${1:-} in
  status) status ;;
  install) install_helper "${2:-}" ;;
  adopt) adopt_package ;;
  uninstall) uninstall_helper ;;
  *) echo "uso: $0 status | install <binário> | adopt | uninstall" >&2; exit 2 ;;
esac
