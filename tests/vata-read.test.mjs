// Etapas 07.3 e 07.4: identidade observada e leitura real somente leitura.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
  identificationRows,
  identitySummary,
  readStatus,
  readingView,
} from "../src/features/vata/model.ts";

const read = (path) =>
  readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

const identity = {
  verdict: "compatible",
  usbId: "0c45:5004",
  revision: "1.05",
  interface: 1,
  collection: "ff1c:0092",
  fingerprintMatches: true,
  port: "pci-0000:0b:00.3-usb-0:4",
};

function snapshot(reading, origin = "device") {
  return {
    hidGeneration: 3,
    revision: 9,
    origin,
    reading: {
      activeSlot: 0,
      effect: { kind: "known", id: 4 },
      brightness: { value: { kind: "level", value: 5 }, read: "confirmed" },
      speed: { value: { kind: "level", value: 3 }, read: "confirmed" },
      direction: null,
      color: null,
      lit: "on",
      rawInfo: "",
      rawRecords: [],
      ...reading,
    },
  };
}

const state = (read, verdict = "compatible") => ({
  id: "live-x-1",
  generation: 1,
  revision: 1,
  identity: { ...identity, verdict },
  read,
});

test("a leitura confirmada vira valores somente leitura e prévia calculada", () => {
  const view = readingView(snapshot({}));
  assert.equal(view.draft.mode, 4);
  assert.equal(view.draft.brightness, 5);
  assert.equal(view.draft.speed, 3);
  assert.equal(view.toggle, "on");
  assert.deepEqual(view.emission, {
    kind: "spectrum",
    gain: 1,
    stepMs: 106.5,
    reverse: false,
  });
  // O sentido vem do byte +3 do perfil ativo, que o Spectrum não mostra.
  const reverse = (rawRecords, activeSlot = 0) =>
    readingView(snapshot({ rawRecords, activeSlot })).emission.reverse;
  assert.equal(reverse(["040503ff00ff0000", "01050300"]), false);
  assert.equal(reverse(["0405030000ff0000", "010503ff"]), true);
  assert.equal(reverse(["040503ff00ff0000", "0405030000"], 1), true);
  assert.equal(view.shows.brightness, true);
  assert.equal(view.shows.speed, true);
  assert.equal(view.shows.direction, false);
  assert.equal(view.shows.color, false);
  // A paleta nunca é lida nesta etapa.
  assert.equal(view.shows.palette, false);
  assert.equal(view.origin, "device");
});

test("o estado aceso só vem da leitura e brilho zero sem validação é desconhecido", () => {
  const off = readingView(
    snapshot({
      brightness: { value: { kind: "level", value: 0 }, read: "confirmed" },
      lit: "off",
    }),
  );
  assert.equal(off.toggle, "off");
  assert.deepEqual(off.emission, { kind: "off" });
  const unknown = readingView(
    snapshot({
      effect: { kind: "known", id: 16 },
      brightness: { value: { kind: "level", value: 0 }, read: "confirmed" },
      speed: null,
      lit: "unknown",
    }),
  );
  assert.equal(unknown.toggle, "unknown");
  // A falta de modelo do Passagem Dupla independe do estado do interruptor.
  assert.deepEqual(unknown.emission, { kind: "unavailable" });
  const solid = readingView(
    snapshot({
      effect: { kind: "known", id: 6 },
      brightness: { value: { kind: "level", value: 0 }, read: "confirmed" },
      color: { value: { r: 0, g: 0, b: 255, flag: 0 }, read: "confirmed" },
      lit: "unknown",
    }),
  );
  assert.deepEqual(solid.emission, { kind: "unknown" });
});

test("cor só desenha o Sólido quando lida e a direção bruta sem par fica sem segmento", () => {
  const solid = readingView(
    snapshot({
      effect: { kind: "known", id: 6 },
      speed: null,
      color: { value: { r: 0, g: 0, b: 255, flag: 0 }, read: "confirmed" },
      lit: "unknown",
    }),
  );
  assert.deepEqual(solid.emission, {
    kind: "uniform",
    color: { r: 0, g: 0, b: 255 },
    gain: 1,
  });
  const noColor = readingView(
    snapshot({ effect: { kind: "known", id: 6 }, speed: null, lit: "unknown" }),
  );
  assert.deepEqual(noColor.emission, { kind: "unknown" });
  const palette = readingView(snapshot({ effect: { kind: "known", id: 17 } }));
  assert.deepEqual(palette.emission, { kind: "unknown" });
  const shadows = readingView(
    snapshot({
      effect: { kind: "known", id: 12 },
      direction: {
        value: { raw: 0x7f, choice: null, physicalConfirmed: false },
        read: "confirmed",
      },
      lit: "unknown",
    }),
  );
  assert.deepEqual(shadows.emission, { kind: "unavailable" });
  const zero = snapshot({
    effect: { kind: "known", id: 12 },
    brightness: { value: { kind: "level", value: 0 }, read: "confirmed" },
    lit: "unknown",
  });
  assert.deepEqual(readingView(zero).emission, { kind: "unavailable" });
  zero.reading.lit = "off";
  assert.deepEqual(readingView(zero).emission, { kind: "off" });
  assert.equal(shadows.shows.direction, true);
  assert.equal(shadows.raw.direction, 0x7f);
});

test("valores fora do domínio e efeitos desconhecidos não são inventados", () => {
  const high = readingView(
    snapshot({
      brightness: {
        value: { kind: "out_of_domain", raw: 40 },
        read: "confirmed",
      },
      speed: { value: { kind: "out_of_domain", raw: 200 }, read: "confirmed" },
      lit: "unknown",
    }),
  );
  assert.equal(high.shows.brightness, false);
  assert.equal(high.shows.speed, false);
  assert.equal(high.raw.brightness, 40);
  assert.equal(high.raw.speed, 200);
  assert.deepEqual(high.emission, { kind: "unknown" });
  const unknown = readingView(
    snapshot({
      effect: { kind: "unknown", id: 19 },
      brightness: { value: { kind: "level", value: 5 }, read: "unconfirmed" },
      speed: null,
      lit: "unknown",
    }),
  );
  assert.equal(unknown.known, false);
  assert.equal(unknown.draft.mode, 19);
  assert.deepEqual(unknown.emission, { kind: "unavailable" });
  assert.equal(unknown.unconfirmed.brightness, true);
});

test("cada estado de leitura tem mensagem e só falhas recuperáveis oferecem nova leitura", () => {
  assert.equal(readStatus(null).retry, false);
  assert.equal(readStatus(state({ kind: "disabled" })).retry, false);
  assert.equal(readStatus(state({ kind: "reading" })).retry, false);
  assert.match(
    readStatus(state({ kind: "blocked" }, "ambiguous")).text,
    /apenas um teclado/,
  );
  assert.match(
    readStatus(state({ kind: "blocked" }, "access_unavailable")).text,
    /aguarda aprovação/,
  );
  assert.match(
    readStatus(state({ kind: "blocked" }, "incompatible_descriptor")).text,
    /Descritor HID incompatível/,
  );
  for (const reason of [
    "timeout",
    "disconnected",
    "permission_denied",
    "invalid_response",
    "device_status",
    "unknown_slot",
    "stale",
    "busy",
    "io",
  ]) {
    const status = readStatus(state({ kind: "failed", reason }));
    assert.ok(status.text.length > 0, reason);
    assert.equal(status.retry, true, reason);
  }
  assert.equal(
    readStatus(state({ kind: "confirmed", snapshot: snapshot({}) })),
    null,
  );
  // A evidência de bancada nunca passa por estado do teclado.
  assert.match(
    readStatus(
      state({ kind: "confirmed", snapshot: snapshot({}, "bench_fixture") }),
    ).text,
    /Leitura simulada com dados de bancada/,
  );
});

test("a identificação mostra os metadados observados e omite a porta sem fonte", () => {
  const rows = identificationRows({ transport: "usb" }, identity);
  const value = (title) => rows.find((row) => row.title === title)?.value;
  assert.equal(value("ID USB"), "0c45:5004");
  assert.equal(value("Revisão USB"), "1.05");
  assert.equal(value("Porta USB"), "pci-0000:0b:00.3-usb-0:4");
  assert.equal(rows.find((row) => row.title === "ID USB").source, "device");
  const noPort = identificationRows(
    { transport: "usb" },
    { ...identity, port: null },
  );
  assert.equal(
    noPort.find((row) => row.title === "Porta USB"),
    undefined,
  );
  // REF-044: sem explicação de onde vêm os dados; só estados úteis.
  assert.equal(identitySummary(identity), null);
  assert.equal(identitySummary(null), null);
  assert.match(
    identitySummary({ ...identity, verdict: "ambiguous" }),
    /distinguir os teclados/,
  );
});

test("a demonstração e o estado físico ficam separados e o IPC do VATA só aceita intenções", () => {
  const page = read("src/features/vata/page.tsx");
  // A leitura física só é observada fora da demonstração.
  assert.match(
    page,
    /useVataState\(device\.id, device\.generation, !demo, true\)/,
  );
  assert.match(page, /!demo && connected && read\?\.kind === "confirmed"/);
  const client = read("src/features/vata/client.ts");
  const invoked = [...client.matchAll(/invoke(?:<[^>]+>)?\("(\w+)"/g)].map(
    (match) => match[1],
  );
  assert.deepEqual([...new Set(invoked)].sort(), [
    "apply_vata",
    "refresh_vata",
    "unwatch_vata",
    "watch_vata",
  ]);
  const manifest = read("src-tauri/build.rs");
  const vata = [...manifest.matchAll(/"(\w*vata\w*)"/g)].map((m) => m[1]);
  assert.deepEqual(vata.sort(), [
    "apply_vata",
    "refresh_vata",
    "unwatch_vata",
    "watch_vata",
  ]);
  // Nenhuma rota IPC aceita bytes HID brutos.
  const commands = read("src-tauri/src/commands/inventory.rs");
  assert.ok(!/fn \w*vata\w*\([^)]*(Vec<u8>|\[u8)/s.test(commands));
  assert.match(
    commands,
    /fn apply_vata\([^)]*intent: alloy_core::vata::control::Intent,?\s*\)/s,
  );
});
