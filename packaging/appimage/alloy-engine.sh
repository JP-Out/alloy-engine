#!/bin/sh
# Lançador do Alloy Engine instalado sem o gerenciador de pacotes (REF-089).
#
# Abre a versão indicada em `current`. Depois de uma atualização, `trial` traz a
# versão nova até a janela dela aparecer; se ela sair antes disso, ou não
# aparecer em 60 s, a versão anterior volta, com as preferências de antes da
# troca. Os arquivos são descritos em src-tauri/src/update/install.rs.
set -u

self=$(readlink -f "$0") || exit 1
root=$(dirname "$self")
data=${XDG_DATA_HOME:-$HOME/.local/share}/com.alloyengine.desktop
limit=${ALLOY_TRIAL_SECONDS:-60}

line() {
  value=
  [ -r "$root/$1" ] && IFS= read -r value <"$root/$1"
  case $value in
  '' | *[!0-9.]* | .*) return 1 ;;
  esac
  printf '%s' "$value"
}

put() {
  printf '%s\n' "$2" >"$root/.$1.novo" && mv -f "$root/.$1.novo" "$root/$1"
}

usable() {
  [ -n "$1" ] && [ -x "$root/versions/$1/AppRun" ]
}

message() {
  echo "alloy-engine: $1" >&2
  command -v notify-send >/dev/null 2>&1 &&
    notify-send -a 'Alloy Engine' 'Alloy Engine' "$1" 2>/dev/null
  return 0
}

# Um processo encerrado que ninguém recolheu ainda aceita `kill -0`.
alive() {
  kill -0 "$1" 2>/dev/null && ! grep -q '^State:.Z' "/proc/$1/status" 2>/dev/null
}

# Reinício pedido pelo próprio Alloy: espera o anterior sair e tira do ambiente
# o que o pacote anterior preparou para as bibliotecas dele.
wait_for_exit() {
  [ -n "${ALLOY_WAIT_PID:-}" ] || return 0
  old=$ALLOY_WAIT_PID
  unset ALLOY_WAIT_PID
  waited=0
  while alive "$old" && [ "$waited" -lt 100 ]; do
    sleep 0.2
    waited=$((waited + 1))
  done
  if [ -n "${APPDIR:-}" ]; then
    XDG_DATA_DIRS=$(printf '%s' "${XDG_DATA_DIRS:-}" | tr ':' '\n' |
      grep -vxF "$APPDIR/usr/share" | awk 'NF && !seen[$0]++' | paste -sd: -)
    if [ -n "$XDG_DATA_DIRS" ]; then export XDG_DATA_DIRS; else unset XDG_DATA_DIRS; fi
  fi
  unset APPDIR GDK_PIXBUF_MODULE_FILE GIO_MODULE_DIR GI_TYPELIB_PATH \
    GSETTINGS_SCHEMA_DIR GTK_DATA_PREFIX GTK_EXE_PREFIX GTK_IM_MODULE_FILE \
    GTK_PATH GTK_THEME
}

# Cada passo pode ser refeito: `trial` só sai no fim, e um corte no meio
# recomeça daqui na próxima abertura.
go_back() {
  previous=$(line previous) || previous=
  if ! usable "$previous"; then
    rm -f "${root:?}/trial" "${root:?}/trial.started"
    message 'A versão nova não abriu, e não há versão anterior. Instale o Alloy de novo.'
    exit 1
  fi
  if [ -s "$root/rollback.sqlite3" ] && [ -d "$data" ]; then
    # O banco da versão nova fica guardado com os diários dele: sozinho, um
    # diário seria aplicado sobre o banco restaurado.
    kept=$data/backups/preferences-$1.sqlite3
    mkdir -p "$data/backups"
    if [ -e "$kept" ] && [ -e "$data/preferences.sqlite3" ]; then
      rm -f "${kept:?}" "${kept:?}-journal" "${kept:?}-wal" "${kept:?}-shm"
    fi
    for part in -journal -wal -shm ''; do
      if [ -e "$data/preferences.sqlite3$part" ]; then
        mv -f "$data/preferences.sqlite3$part" "$kept$part"
      fi
    done
    mv -f "$root/rollback.sqlite3" "$data/preferences.sqlite3"
  fi
  put failed "$1"
  if put current "$previous"; then
    rm -f "${root:?}/trial" "${root:?}/trial.started"
  fi
  shift
  exec "$root/versions/$previous/AppRun" "$@"
}

current=$(line current) || current=
trial=$(line trial) || trial=

# PID, hora de início e boot: um processo sem depender do caminho que o abriu.
identity() {
  stat=$(cat "/proc/$1/stat" 2>/dev/null) || return 1
  owner=$1
  # O nome do processo, entre parênteses, pode ter espaços.
  # shellcheck disable=SC2086
  set -- ${stat##*) }
  printf '%s %s %s' "$owner" "${20}" "$(cat /proc/sys/kernel/random/boot_id 2>/dev/null)"
}

# Outro lançador já cuida da prova: este só leva o pedido à janela aberta.
watched() {
  [ -r "$root/trial.started" ] && IFS= read -r record <"$root/trial.started" || return 1
  watcher=${record%% *}
  case $watcher in '' | *[!0-9]*) return 1 ;; esac
  alive "$watcher" && [ "$(identity "$watcher")" = "$record" ]
}

# Assume a prova. O link só é criado se ninguém a assumiu antes.
claim() {
  note=$root/.trial.$$
  identity $$ >"$note" 2>/dev/null && echo >>"$note"
  ln "$note" "$root/trial.started" 2>/dev/null
  claimed=$?
  rm -f "${note:?}"
  return "$claimed"
}

if [ -n "$trial" ] && [ "$trial" = "$current" ] && ! watched; then
  # Uma prova anterior foi cortada no meio (queda de energia, por exemplo).
  if [ -e "$root/trial.started" ] || ! usable "$trial"; then
    go_back "$trial" "$@"
  fi
  if claim || ! watched; then
    wait_for_exit
    "$root/versions/$trial/AppRun" "$@" &
    child=$!
    stopping=
    trap 'stopping=1; kill "$child" 2>/dev/null' INT TERM HUP
    waited=0
    while [ -e "$root/trial" ]; do
      if [ -n "$stopping" ]; then
        # A sessão terminou no meio da prova: ela recomeça na próxima abertura.
        rm -f "${root:?}/trial.started"
        exit 0
      fi
      if ! alive "$child"; then
        if wait "$child"; then
          # Saiu porque quis (início automático desligado, ou já havia uma
          # janela): não prova nada, e a prova continua pendente.
          rm -f "${root:?}/trial.started"
          exit 0
        fi
        go_back "$trial" "$@"
      fi
      if [ "$waited" -ge $((limit * 2)) ]; then
        kill "$child" 2>/dev/null
        sleep 2
        kill -9 "$child" 2>/dev/null
        go_back "$trial" "$@"
      fi
      sleep 0.5
      waited=$((waited + 1))
    done
    wait "$child"
    exit $?
  fi
fi

wait_for_exit
if ! usable "$current"; then
  previous=$(line previous) || previous=
  if ! usable "$previous"; then
    message 'Instalação incompleta. Instale o Alloy de novo.'
    exit 1
  fi
  current=$previous
fi
exec "$root/versions/$current/AppRun" "$@"
