#!/bin/sh
# Gera todos os ícones do aplicativo a partir da matriz original da marca 03B,
# exportada do Figma (src/assets/alloy-03b.svg). A geometria não muda: só o
# viewBox cresce, para deixar a margem transparente que os outros ícones têm
# (REF-095). Na matriz, o símbolo ocupa o quadro inteiro, de 24 x 24.
set -eu
cd "$(dirname "$0")/../.."
src=src/assets/alloy-03b.svg
out=packaging/arch/icons
name=com.alloyengine.desktop
grep -q 'viewBox="0 0 24 24"' "$src"

# Matriz com margem de $1 px em cada lado de um quadro de $2 px.
with_margin() {
  awk -v m="$1" -v s="$2" '{
    side = 24 * s / (s - 2 * m); edge = (side - 24) / 2
    sub(/viewBox="0 0 24 24"/, sprintf("viewBox=\"-%.6f -%.6f %.6f %.6f\"", edge, edge, side, side))
    print
  }' "$src"
}

# Aplicativo: 1/12 de margem em cada lado (símbolo de 20 px num ícone de 24),
# arredondada para o pixel inteiro, para as bordas retas ficarem nítidas.
mkdir -p "$out/scalable"
with_margin 2 24 > "$out/scalable/$name.svg"
for size in 16 24 32 48 64 128 192 256 512; do
  mkdir -p "$out/${size}x${size}"
  with_margin $(((size + 6) / 12)) "$size" |
    rsvg-convert -w "$size" -h "$size" -o "$out/${size}x${size}/$name.png"
done
cp "$out/192x192/$name.png" src-tauri/icons/icon.png

# Bandeja: em branco (REF-080), com 1/9 de margem em cada lado (símbolo de
# 14 px num ícone de 18).
with_margin 2 18 | sed 's/#1196FF/#FFFFFF/g' |
  rsvg-convert -w 144 -h 144 -o src-tauri/icons/tray.png
