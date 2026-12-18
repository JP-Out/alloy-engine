#!/bin/sh
# Medição acústica do EQ do ASTRO A50 (REF-013/017, TESTING.md).
# Toca ruído rosa num canal do A50 e grava pelo microfone do headset, com a
# concha encostada nele, enquanto a bancada `approved-inuse-measure` muda o EQ
# do slot em uso. Exige a autorização da bancada, o Alloy fechado e o sidetone
# que a própria bancada zera durante as fases.
# Uso: medir.sh DIRETÓRIO_PRIVADO [SLOT_EM_USO=3] [SLOT_DE_PASSAGEM=2] [CANAL=game|chat]
set -u
D=$1; SLOT=${2:-3}; PASSAGEM=${3:-2}; CANAL=${4:-game}
S=$(cd "$(dirname "$0")" && pwd)
RAIZ=$(git -C "$S" rev-parse --show-toplevel)
mkdir -p -m 700 "$D"
python3 -I "$S/rosa.py" "$D/rosa.wav" 75
date +%s%3N > "$D/inicio-gravacao"
pw-record --target alsa_input.usb-Astro_Gaming_Astro_A50-00.mono-chat --rate 16000 --channels 1 --format s16 "$D/gravacao.wav" &
REC=$!
pw-play --target "alsa_output.usb-Astro_Gaming_Astro_A50-00.stereo-$CANAL" "$D/rosa.wav" &
PLAY=$!
sleep 2
cd "$RAIZ" && ALLOY_ASTRO_REF_BENCH=approved-inuse-measure ALLOY_ASTRO_EQ_ORIGINAL_SLOT=$SLOT ALLOY_ASTRO_EQ_SLOT=$PASSAGEM \
  cargo test --locked -p alloy-engine authorized_astro_ref_013_017 -- --ignored --nocapture > "$D/bancada.log" 2>&1
STATUS=$?
kill "$PLAY" "$REC" 2>/dev/null; wait "$PLAY" "$REC" 2>/dev/null
grep -E "MARCA|Medição|panicked|test result" "$D/bancada.log" | tail -15
[ $STATUS -eq 0 ] && python3 -I "$S/analise.py" "$D/gravacao.wav" "$D/inicio-gravacao" "$D/bancada.log"
exit $STATUS
