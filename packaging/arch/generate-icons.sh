#!/bin/sh
# Gera os ícones hicolor a partir da matriz original da marca 03B, exportada do
# Figma (src/assets/alloy-03b.svg). A versão vetorial é a cópia byte a byte do
# original; os PNGs são só rasterizações dele, sem alteração de geometria.
set -eu
cd "$(dirname "$0")/../.."
src=src/assets/alloy-03b.svg
out=packaging/arch/icons
mkdir -p "$out/scalable"
cp "$src" "$out/scalable/com.alloyengine.desktop.svg"
for size in 16 24 32 48 64 128 192 256 512; do
  mkdir -p "$out/${size}x${size}"
  rsvg-convert -w "$size" -h "$size" "$src" -o "$out/${size}x${size}/com.alloyengine.desktop.png"
done
