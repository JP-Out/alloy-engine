// Gera os ícones por tipo das notificações do sistema (REF-026): o ícone Lucide
// de 20 px no quadro arredondado de 40 px do Figma, em 96 px, com fundo
// translúcido para funcionar em temas claros e escuros do gerenciador.
// Requer `rsvg-convert`. Uso: node scripts/notification-icons.mjs
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { BatteryLow, Plug, TriangleAlert, Unplug } from "lucide-react";

const accent = { color: "#1196ff", tile: "#1196ff", opacity: 36 / 255 };
const error = { color: "#ff7183", tile: "#808080", opacity: 36 / 255 };
const icons = {
  "battery-low": [BatteryLow, accent],
  plug: [Plug, accent],
  unplug: [Unplug, accent],
  "triangle-alert": [TriangleAlert, error],
};

for (const [name, [Icon, { color, tile, opacity }]] of Object.entries(icons)) {
  // Traço de 1,5 px em 20 px: 1,8 na grade de 24 do Lucide.
  const icon = renderToStaticMarkup(
    createElement(Icon, { x: 10, y: 10, size: 20, color, strokeWidth: 1.8 }),
  );
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" rx="8" fill="${tile}" fill-opacity="${opacity}"/>${icon}</svg>`;
  const output = fileURLToPath(
    new URL(`../src-tauri/icons/notifications/${name}.png`, import.meta.url),
  );
  execFileSync("rsvg-convert", ["-w", "96", "-h", "96", "-o", output], {
    input: svg,
  });
}
