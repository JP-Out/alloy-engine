// Grava os desenhos Alloy Core em src/assets/alloy-core (REF-065).
// Uso: node scripts/alloy-core-drawings.mjs <exportação.json>
// A exportação é um objeto { "<conjunto>|<variante>": "<svg>" } com as matrizes
// da página 05 do Figma (nó 652:49320), cada uma de `exportAsync` em SVG_STRING.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const finishes = {
  Petróleo: "teal",
  Verde: "green",
  Preto: "black",
  Branco: "white",
  Azul: "blue",
  Vermelho: "red",
  Amarelo: "yellow",
};
const links = { "Com fio": "wired", "Sem fio": "wireless" };
/** Uma área por conjunto, para o desenho não mudar de tamanho nem de lugar. */
const sets = {
  "Alloy Core / Headset": {
    kind: "headset",
    option: ["Microfone", { Com: "mic", Sem: "no-mic" }],
    area: [0, 0, 320, 320],
  },
  "Alloy Core / Mouse": { kind: "mouse", area: [0, 0, 320, 320] },
  // O teclado ocupa só o meio do quadro: sem as faixas vazias, ele cabe nas
  // áreas largas do aplicativo no tamanho do protótipo.
  "Alloy Core / Teclado": {
    kind: "keyboard",
    option: ["Formato", { Compacto: "compact", Numérico: "numpad" }],
    area: [0, 60, 320, 166],
  },
};
const COUNT = 70;

const [path] = process.argv.slice(2);
if (!path) throw new Error("Informe a exportação em JSON.");
const drawings = new Map();
for (const [key, svg] of Object.entries(JSON.parse(readFileSync(path)))) {
  const [set, variant] = key.split("|");
  const { kind, option, area } = sets[set] ?? {};
  const properties = Object.fromEntries(
    variant.split(", ").map((part) => part.split("=")),
  );
  const name = [
    kind,
    finishes[properties.Cor],
    links[properties.Conexão],
    ...(option ? [option[1][properties[option[0]]]] : []),
  ];
  if (name.includes(undefined)) throw new Error(`Variante estranha: ${key}`);
  const root = svg.match(/^<svg width="(\d+)" height="\d+" viewBox="[^"]*"/);
  if (!root) throw new Error(`SVG inesperado: ${key}`);
  // Um cabo que passa da matriz alarga o quadro exportado dos dois lados.
  const [x, y, width, height] = area;
  const left = x + (Number(root[1]) - 320) / 2;
  drawings.set(
    `${name.join("-")}.svg`,
    svg.replace(
      root[0],
      `<svg width="${width}" height="${height}" viewBox="${left} ${y} ${width} ${height}"`,
    ),
  );
}
if (drawings.size !== COUNT)
  throw new Error(`${drawings.size} desenhos em vez de ${COUNT}.`);

const target = fileURLToPath(
  new URL("../src/assets/alloy-core/", import.meta.url),
);
rmSync(target, { recursive: true, force: true });
mkdirSync(target, { recursive: true });
for (const [name, svg] of drawings) writeFileSync(target + name, svg);
console.log(`${drawings.size} desenhos em src/assets/alloy-core.`);
