#!/bin/sh
# Instala o Alloy Engine em qualquer distribuição, sem gerenciador de pacotes:
#
#   curl -fsSL https://github.com/JP-Out/alloy-engine/releases/latest/download/instalar.sh | sh
#
#   instalar.sh                    instala ou repara
#   instalar.sh remover            remove o programa e o acesso aos aparelhos
#   instalar.sh --arquivo CAMINHO  usa um AppImage já baixado
#
# O Alloy fica em ~/.local/share/alloy-engine e se atualiza sozinho. A senha é
# pedida uma vez, para as regras de acesso aos aparelhos. Os seus ajustes ficam
# em ~/.local/share/com.alloyengine.desktop e nunca são apagados daqui.
#
# VERSAO e SOMA são preenchidos por packaging/appimage/empacotar.sh.
set -eu

VERSAO='@VERSAO@'
SOMA='@SOMA@'
ORIGEM=${ALLOY_ORIGEM:-https://github.com/JP-Out/alloy-engine/releases/download/v$VERSAO}

: "${HOME:?}"
share=${XDG_DATA_HOME:-$HOME/.local/share}
root=$share/alloy-engine
bin=$HOME/.local/bin
entry=$share/applications/com.alloyengine.desktop.desktop
icons=$share/icons/hicolor
startup=${XDG_CONFIG_HOME:-$HOME/.config}/autostart/com.alloyengine.desktop.desktop

fail() {
  echo "Alloy: $1" >&2
  exit 1
}

admin() {
  if command -v sudo >/dev/null 2>&1; then
    sudo "$@"
  elif command -v doas >/dev/null 2>&1; then
    doas "$@"
  elif command -v pkexec >/dev/null 2>&1; then
    pkexec "$@"
  else
    return 127
  fi
}

# O programa aberto, procurado pelo executável de cada processo do usuário.
running() {
  # O executável aparece com o caminho real, e a casa pode ser um link.
  real=$(readlink -f "$root") || return 1
  for process in /proc/[0-9]*/exe; do
    case $(readlink "$process" 2>/dev/null) in
    "$real"/versions/*/usr/bin/alloy-engine*) return 0 ;;
    esac
  done
  return 1
}

remove() {
  if running; then fail 'feche o Alloy antes de remover.'; fi
  script=
  for candidate in "$root"/versions/*/usr/lib/alloy-engine/permissoes.sh; do
    [ -f "$candidate" ] && script=$candidate
  done
  if [ -e /var/lib/alloy-engine ] && [ -n "$script" ]; then
    echo 'A senha é para retirar o acesso aos aparelhos.'
    admin /bin/sh "$script" remover ||
      fail 'o acesso aos aparelhos não foi retirado. Nada foi removido.'
  fi
  for size in 16x16 24x24 32x32 48x48 64x64 128x128 192x192 256x256 512x512 scalable; do
    rm -f "${icons:?}/$size/apps/com.alloyengine.desktop.png" \
      "${icons:?}/$size/apps/com.alloyengine.desktop.svg"
  done
  if [ "$(readlink "$bin/alloy-engine" 2>/dev/null)" = "$root/alloy-engine" ]; then
    rm -f "${bin:?}/alloy-engine"
  fi
  rm -f "${entry:?}" "${startup:?}"
  # Só a pasta que este instalador criou.
  if [ -f "$root/current" ] && [ -d "$root/versions" ]; then
    rm -rf "${share:?}/alloy-engine"
  fi
  echo "Alloy removido. Os seus ajustes continuam em $share/com.alloyengine.desktop."
}

# Compara duas versões "maior.menor".
older() {
  [ "${1%%.*}" -lt "${2%%.*}" ] ||
    { [ "${1%%.*}" -eq "${2%%.*}" ] && [ "${1#*.}" -lt "${2#*.}" ]; }
}

library() {
  if { ldconfig -p || /sbin/ldconfig -p; } 2>/dev/null | grep -q "$1"; then
    return 0
  fi
  for place in /usr/lib /usr/lib64 /usr/lib/x86_64-linux-gnu; do
    if [ -e "$place/$1" ]; then return 0; fi
  done
  return 1
}

check_system() {
  if [ "$(id -u)" = 0 ]; then
    fail 'rode com o seu usuário, sem sudo. A senha é pedida no fim.'
  fi
  [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] ||
    fail 'só há versão para Linux de 64 bits (x86_64).'
  glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null | cut -d' ' -f2 | cut -d. -f1-2) || glibc=
  [ -n "$glibc" ] || fail 'este sistema não usa a glibc, de que o Alloy precisa.'
  if older "$glibc" 2.39; then
    fail "este sistema é antigo demais (glibc $glibc; o Alloy precisa da 2.39)."
  fi
  library libpipewire-0.3.so.0 ||
    fail 'falta o PipeWire, o sistema de som que o Alloy usa. Instale-o e tente de novo.'
  # Sem ela, a janela abre em branco. Um KDE enxuto pode não trazer.
  library libGLESv2.so.2 ||
    fail 'falta a biblioteca libGLESv2. Instale o pacote libgles2 (Debian e Ubuntu) ou libglvnd-gles (Fedora) e tente de novo.'
}

download() {
  if command -v curl >/dev/null 2>&1; then
    curl -fL --retry 3 --progress-bar -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$2" "$1"
  else
    fail 'é preciso ter curl ou wget.'
  fi
}

work=
cleanup() {
  if [ -n "$work" ]; then rm -rf "${work:?}"; fi
}

install_app() {
  check_system
  if running; then fail 'feche o Alloy e tente de novo.'; fi
  case $VERSAO in
  '' | *[!0-9.]*) fail 'instalador sem versão. Baixe o da página de versões.' ;;
  esac

  mkdir -p "$root/versions"
  trap cleanup EXIT
  trap 'exit 1' INT TERM HUP
  work=$(mktemp -d "$root/versions/.nova-XXXXXX")
  package=$work/alloy.AppImage
  if [ -n "$1" ]; then
    cp -- "$1" "$package" || fail "não foi possível ler $1."
  else
    echo "Baixando o Alloy $VERSAO…"
    download "$ORIGEM/Alloy-Engine-$VERSAO-x86_64.AppImage" "$package" ||
      fail 'o download falhou. Confira a conexão e tente de novo.'
  fi
  printf '%s  %s\n' "$SOMA" "$package" | sha256sum -c >/dev/null 2>&1 ||
    fail 'o arquivo baixado não confere com o publicado. Nada foi instalado.'

  chmod 700 "$package"
  (cd "$work" && ./alloy.AppImage --appimage-extract >/dev/null 2>&1) ||
    fail 'não foi possível abrir o pacote.'
  new=$work/squashfs-root
  [ "$(cat "$new/usr/lib/alloy-engine/version" 2>/dev/null)" = "$VERSAO" ] ||
    fail 'o pacote não é da versão esperada.'

  previous=$(cat "$root/current" 2>/dev/null) || previous=
  # A pasta antiga da mesma versão sai inteira, junto com a de trabalho.
  if [ -d "$root/versions/$VERSAO" ]; then
    mv "$root/versions/$VERSAO" "$work/antiga"
  fi
  mv "$new" "$root/versions/$VERSAO"
  parts=$root/versions/$VERSAO/usr/lib/alloy-engine
  cp "$parts/alloy-engine.sh" "$root/.alloy-engine.novo"
  chmod 755 "$root/.alloy-engine.novo"
  mv -f "$root/.alloy-engine.novo" "$root/alloy-engine"
  rm -f "${root:?}/trial" "${root:?}/trial.started" "${root:?}/failed" \
    "${root:?}/ready.json"
  if [ -n "$previous" ] && [ "$previous" != "$VERSAO" ]; then
    printf '%s\n' "$previous" >"$root/previous"
  fi
  printf '%s\n' "$VERSAO" >"$root/current"

  mkdir -p "$bin" "$(dirname "$entry")" "$icons"
  ln -sfn "$root/alloy-engine" "$bin/alloy-engine"
  cp -r "$parts/icons/." "$icons/"
  # Caminho completo: a sessão gráfica pode não ter ~/.local/bin no PATH.
  sed "s|^Exec=.*|Exec=\"$root/alloy-engine\"|" \
    "$parts/com.alloyengine.desktop.desktop" >"$entry"
  # Início automático já ligado, talvez por um pacote que vai sair: a mesma
  # escolha, com o lançador desta instalação.
  if [ -f "$startup" ] && [ ! -L "$startup" ]; then
    sed "s|^Exec=.*|Exec=\"$root/alloy-engine\" --autostart|; s|^TryExec=.*|TryExec=$root/alloy-engine|" \
      "$startup" >"$startup.novo" && mv -f "$startup.novo" "$startup"
  fi
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$(dirname "$entry")" 2>/dev/null || :
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -qtf "$icons" 2>/dev/null || :
  fi

  installed=$(cat /var/lib/alloy-engine/permissions.id 2>/dev/null) || installed=
  if [ "$(cat "$parts/permissions.id")" != "$installed" ]; then
    echo 'A senha é para liberar o acesso ao headset, ao teclado e ao mouse.'
    if admin /bin/sh "$parts/permissoes.sh"; then
      echo 'Reconecte os aparelhos uma vez para o acesso valer.'
    else
      echo 'O Alloy foi instalado, mas sem acesso aos aparelhos.' >&2
      echo 'Rode o instalador de novo para liberar.' >&2
    fi
  fi
  if [ -x /usr/bin/alloy-engine ]; then
    echo 'Há outro Alloy instalado pelo sistema, em /usr/bin. Remova-o para não abrir o errado.'
  fi
  echo "Alloy $VERSAO instalado. Abra pelo menu de aplicativos."
}

# Dentro de uma função: um download cortado no meio não executa metade do script.
main() {
  case ${1:-} in
  remover) remove ;;
  --arquivo) install_app "${2:?informe o arquivo}" ;;
  '') install_app '' ;;
  *) fail "opção desconhecida: $1" ;;
  esac
}

main "$@"
