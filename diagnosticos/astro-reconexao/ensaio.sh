#!/usr/bin/env bash
# Repete tirar e religar a base do A50 com o observador de áudio do Alloy aberto.
# Tudo é de mentira e descartável: PipeWire próprio em /tmp e um /sys vazio num
# namespace separado. Não toca no headset, no som da sessão nem no /sys real.
# Uso, como usuário comum: diagnosticos/astro-reconexao/ensaio.sh [comando...]
# Com um comando, roda-o nesse ambiente em vez do teste de religar a base.
set -euo pipefail
raiz=$(cd "$(dirname "$0")/../.." && pwd)
area=$(mktemp -d /tmp/alloy-reconexao.XXXXXX)
trap 'kill "${servidor:-}" 2>/dev/null || true; rm -rf "$area"' EXIT

cc -Wall -O1 -o "$area/base" "$raiz/diagnosticos/astro-reconexao/base.c" \
  $(pkg-config --cflags --libs libpipewire-0.3)
cd "$raiz"
(( $# )) || teste=$(cargo test --locked -p alloy-engine --no-run --message-format=json |
  python3 -c 'import json, sys
for linha in sys.stdin:
    item = json.loads(linha)
    if item.get("executable") and item["profile"]["test"]: print(item["executable"])')

cat >"$area/isolado.conf" <<'CONF'
context.properties = { core.daemon = true, core.name = alloy-test, support.dbus = false }
context.spa-libs = {
  audio.convert.* = audioconvert/libspa-audioconvert
  support.* = support/libspa-support
}
context.modules = [
  { name = libpipewire-module-protocol-native }
  { name = libpipewire-module-spa-node-factory }
  { name = libpipewire-module-client-node }
  { name = libpipewire-module-client-device }
  { name = libpipewire-module-access }
  { name = libpipewire-module-adapter }
  { name = libpipewire-module-metadata }
  { name = libpipewire-module-link-factory }
]
CONF
export XDG_RUNTIME_DIR=$area PIPEWIRE_RUNTIME_DIR=$area
env -u PIPEWIRE_REMOTE pipewire -c "$area/isolado.conf" &
servidor=$!
for _ in $(seq 50); do [[ -S $area/alloy-test ]] && break; sleep 0.1; done

export PIPEWIRE_REMOTE=alloy-test ALLOY_TEST_BASE=$area/base SYSTEMD_DEVICE_VERIFY_SYSFS=0
unshare --user --map-root-user --mount bash -euc '
  mount -t tmpfs descartavel /sys
  mount -t tmpfs descartavel /run
  touch /sys/alloy-test
  exec "$@"' _ "${@:-${teste:-}}" ${teste:+--ignored --nocapture isolated_base_reconnection}
