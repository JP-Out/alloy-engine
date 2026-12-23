import type {
  EqBand,
  EqBands,
  EqPreset,
  EqPresetEdit,
  EqResponsePoint,
} from "../../../lib/contracts.ts";

export const MIN_GAIN = -7;
export const MAX_GAIN = 7;
export const MIN_FREQUENCY = 80;
export const MAX_FREQUENCY = 15_000;
export const Q12 = 4096;

export function clamp(value: number, min: number, max: number) {
  return Math.max(min, Math.min(max, value));
}

export function frequencyPosition(frequency: number) {
  return Math.log10(frequency / 20) / 3;
}

export function plotFrequency(position: number) {
  return clamp(Math.round(20 * 1000 ** position), MIN_FREQUENCY, MAX_FREQUENCY);
}

export function curveLimit(points: EqResponsePoint[]) {
  const largest = points.reduce(
    (max, point) => Math.max(max, Math.abs(point.calculatedGainDb)),
    0,
  );
  return Math.max(12, Math.ceil(largest / 6) * 6);
}

export function plotY(db: number, limit: number) {
  return ((limit - db) * 50) / limit;
}

export function draggedBand(
  start: Pick<EqBand, "gainDb" | "frequencyHz">,
  scaleAtPress: number,
  delta: { x: number; y: number },
) {
  return {
    frequencyHz: plotFrequency(frequencyPosition(start.frequencyHz) + delta.x),
    gainDb: clamp(
      Math.round(start.gainDb - 2 * delta.y * scaleAtPress),
      MIN_GAIN,
      MAX_GAIN,
    ),
  };
}

export function bandValue(field: keyof BandPatch, text: string, band: EqBand) {
  const normalized = text.trim().replace(",", ".");
  if (!/^[+-]?\d+(?:\.\d+)?$/.test(normalized)) return null;
  const value = Number(normalized);
  if (field === "bandwidthRaw") {
    if (band.kind !== "peaking" || value < 0.1 || value > 3) return null;
    if (value === Number((band.bandwidthRaw / Q12).toFixed(2))) {
      return band.bandwidthRaw;
    }
    if ((value * 100) % 10 > 1e-8 && (value * 100) % 10 < 10 - 1e-8)
      return null;
    return value === 0.1 ? 409 : Math.round(value * Q12);
  }
  if (!Number.isInteger(value)) return null;
  const [min, max] =
    field === "gainDb" ? [MIN_GAIN, MAX_GAIN] : [MIN_FREQUENCY, MAX_FREQUENCY];
  return value < min || value > max ? null : value;
}

type BandPatch = Partial<
  Pick<EqBand, "gainDb" | "frequencyHz" | "bandwidthRaw">
>;
type SaveError = "failed" | "conflict" | null;
type Entry = {
  preset: EqPreset;
  baseline: EqBands;
  draft: EqBands;
  completed: EqBands;
  history: EqBands[];
  saving: boolean;
  error: SaveError;
};

function entry(preset: EqPreset): Entry {
  return {
    preset,
    baseline: preset.bands,
    draft: preset.bands,
    completed: preset.bands,
    history: [],
    saving: false,
    error: null,
  };
}

// Única regra de visibilidade do Desfazer: há edição a desfazer desde a última
// referência (abertura, descarte, recarga ou Restaurar).
export const canUndo = (item: Pick<Entry, "history">) =>
  item.history.length > 0;

const graphemes = new Intl.Segmenter(undefined, { granularity: "grapheme" });
const trimmed = (text: string) =>
  text.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
const copyPrefixes = ["Cópia de", "Copy of"];
// Limites de nome do núcleo (`validated_name`): 64 grafemas depois de aparar e
// 4096 bytes em UTF-8.
const NAME_LIMIT = 64;
const NAME_BYTES = 4096;
const encoder = new TextEncoder();
const fits = (name: string) =>
  encoder.encode(name).length <= NAME_BYTES &&
  Array.from(graphemes.segment(name)).length <= NAME_LIMIT;

// Nome de cópia com o prefixo, a base e o sufixo, cortando o fim da base até
// caber nos limites (se nada dela couber, fica só o prefixo e o sufixo).
function fitted(prefix: string, base: string, suffix: string) {
  const parts = Array.from(graphemes.segment(base), ({ segment }) => segment);
  const build = (keep: number) =>
    [prefix, trimmed(parts.slice(0, keep).join(""))].filter(Boolean).join(" ") +
    suffix;
  let keep = parts.length;
  let name = build(keep);
  while (keep > 0 && !fits(name)) name = build(--keep);
  return name;
}

// Numeração que esta função gera no fim do nome: " (2)" ou maior, ou só "(2)"
// quando a base é vazia.
const numbered = /^(?:(.*?)\p{White_Space}+)?\(([2-9]|[1-9]\d+)\)$/su;

// REF-031: nome sugerido ao duplicar. "Cópia de X" e, se já existir, "Cópia de
// X (2)", "(3)"…; duplicar uma cópia não acumula o prefixo (o de qualquer
// idioma) nem o número. Os nomes são comparados sem diferenciar maiúsculas, e
// o fim do nome original é cortado para caber nos limites; se nada dele
// couber, fica só o prefixo (com o número).
export function copyName(
  source: string,
  prefix: string,
  taken: Iterable<string>,
) {
  const fold = (name: string) => trimmed(name).toLocaleLowerCase();
  const names = Array.from(taken, trimmed);
  const used = new Set(names.map(fold));
  // Prefixo (de qualquer idioma) seguido do nome, ou só o prefixo (sugestão de
  // um nome que não coube nos limites).
  const copyOf = (name: string) => {
    const lower = name.toLocaleLowerCase();
    const found = [prefix, ...copyPrefixes].find((item) => {
      const start = item.toLocaleLowerCase();
      return lower === start || lower.startsWith(`${start} `);
    });
    return found && { prefix: found, rest: trimmed(name.slice(found.length)) };
  };
  let base = trimmed(source);
  let first = 1;
  const copy = copyOf(base);
  if (copy) {
    base = copy.rest;
    // O número final só é a numeração gerada quando outra cópia existente
    // é da mesma série, isto é, quando esta função geraria exatamente este
    // nome a partir dela; senão ele faz parte do nome ("Rock (2024)", ou um
    // preset chamado "(2)"). A base da série pode ter sido cortada para caber.
    const match = numbered.exec(copy.rest);
    const own = fold(source);
    const series =
      match &&
      names.some((name) => {
        const other = name && fold(name) !== own ? copyOf(name) : undefined;
        if (!other || fold(other.prefix) !== fold(copy.prefix)) return false;
        const plain = numbered.exec(other.rest)?.[1] ?? other.rest;
        const generated = fitted(copy.prefix, plain, ` (${match[2]})`);
        return fold(generated) === own;
      });
    if (match && series) {
      base = trimmed(match[1] ?? "");
      // A série continua na numeração: o nome sem número já é dela (ou é a
      // versão sem corte de uma base cortada).
      if (fold(copy.prefix) === fold(prefix)) first = 2;
    }
  }
  for (let count = first; ; count += 1) {
    const name = fitted(prefix, base, count === 1 ? "" : ` (${count})`);
    if (!used.has(fold(name))) return name;
  }
}

export const eqKey = ({ id, revision }: EqPreset) => ({
  id,
  expectedRevision: revision,
});

export function sameBands(left: EqBands, right: EqBands) {
  return left.every((band, i) => {
    const other = right[i];
    return (
      other !== undefined &&
      band.gainDb === other.gainDb &&
      band.frequencyHz === other.frequencyHz &&
      band.bandwidthRaw === other.bandwidthRaw
    );
  });
}

export function staleEq(reason: unknown) {
  return (
    typeof reason === "object" &&
    reason !== null &&
    "code" in reason &&
    reason.code === "stale_revision"
  );
}

/** Entrada que mostra um slot da memória do headset, e não um preset. */
export const isSlot = (id: string) => id.startsWith("slot:");

type SlotEdit = (id: string, bands: EqBands) => void;

type Snapshot = {
  entries: Entry[];
  selected: string | null;
  mode: "basic" | "advanced";
  band: number;
  loading: boolean;
  loadError: boolean;
};

export class EqualizerLibrary {
  private state: Snapshot = {
    entries: [],
    selected: null,
    mode: "basic",
    band: 1,
    loading: false,
    loadError: false,
  };
  private listeners = new Set<() => void>();
  private slotEdits = new Set<SlotEdit>();
  /** Preset que tocava em prévia quando a tela fechou (REF-060). */
  leftPreview: string | null = null;

  private api: {
    list: () => Promise<EqPreset[]>;
    edit: (request: EqPresetEdit) => Promise<EqPreset>;
  };

  constructor(
    api: EqualizerLibrary["api"],
    view?: Pick<Snapshot, "mode" | "band"> | null,
  ) {
    this.api = api;
    // Recarregar (REF-011) mantém o modo e a banda em edição.
    if (view) this.state = { ...this.state, ...view };
  }

  snapshot = () => this.state;
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  /** Avisa cada edição do usuário num slot: ela vai na hora para o headset. */
  onSlotEdit(listener: SlotEdit) {
    this.slotEdits.add(listener);
    return () => {
      this.slotEdits.delete(listener);
    };
  }

  private publish(patch: Partial<Snapshot>) {
    this.state = { ...this.state, ...patch };
    this.listeners.forEach((listener) => listener());
  }

  get(id: string) {
    return this.state.entries.find(({ preset }) => preset.id === id);
  }

  private update(id: string, patch: Partial<Entry>) {
    this.publish({
      entries: this.state.entries.map((item) =>
        item.preset.id === id ? { ...item, ...patch } : item,
      ),
    });
  }

  /** Alteração feita pelo usuário, ao contrário das leituras do headset. */
  private edit(id: string, patch: Partial<Entry> & { draft: EqBands }) {
    const before = this.get(id)?.draft;
    this.update(id, patch);
    if (isSlot(id) && before && !sameBands(before, patch.draft))
      this.slotEdits.forEach((listener) => listener(id, patch.draft));
  }

  async load() {
    if (this.state.entries.length || this.state.loading) return;
    this.publish({ loading: true, loadError: false });
    try {
      const presets = await this.api.list();
      this.publish({
        entries: presets.map(entry),
        selected: presets[0]?.id ?? null,
      });
    } catch {
      this.publish({ loadError: true });
    } finally {
      this.publish({ loading: false });
    }
  }

  select(id: string) {
    if (this.get(id)) this.publish({ selected: id });
  }

  setMode(mode: Snapshot["mode"]) {
    this.publish({ mode });
  }

  selectBand(band: number) {
    this.publish({ band });
  }

  accept(preset: EqPreset, select = false) {
    if (this.get(preset.id)) this.update(preset.id, { preset });
    else this.publish({ entries: [...this.state.entries, entry(preset)] });
    if (select) this.select(preset.id);
  }

  discard(id: string) {
    const current = this.get(id);
    if (current?.preset.origin === "factory")
      this.update(id, entry(current.preset));
  }

  /**
   * Leva aos slots a última leitura do headset. O editor mostra o banco ativo e
   * a referência do Restaurar é o banco gravado. Uma edição ainda não
   * confirmada (`keep`) continua no editor; uma mudança feita fora do Alloy
   * aparece nele e encerra o histórico, que não vale mais. Slots de uma conexão
   * anterior saem, e a seleção segue para o mesmo slot da conexão atual.
   */
  syncSlots(
    prefix: string,
    slots: {
      name: string;
      active: EqBands;
      saved: EqBands;
      /** `keep`: há edição a caminho; `reset`: a última edição falhou. */
      draft: "keep" | "follow" | "reset";
    }[],
  ) {
    const synced = slots.map(({ name, active, saved, draft }, index) => {
      const id = `${prefix}${index + 1}`;
      const current = this.get(id);
      const preset: EqPreset = {
        id,
        origin: "factory",
        schemaVersion: 1,
        revision: 0,
        name,
        bands: active,
      };
      const kept =
        current &&
        draft !== "reset" &&
        (draft === "keep" ||
          sameBands(current.draft, active) ||
          sameBands(current.completed, active));
      return kept
        ? { ...current, preset, baseline: saved }
        : { ...entry(preset), baseline: saved };
    });
    const { selected } = this.state;
    this.publish({
      entries: [
        ...this.state.entries.filter(({ preset }) => !isSlot(preset.id)),
        ...synced,
      ],
      selected:
        selected && isSlot(selected)
          ? `${prefix}${selected.slice(selected.lastIndexOf(":") + 1)}`
          : selected,
    });
  }

  /** Leva as bandas de um preset ao slot, como uma edição que se desfaz. */
  applyToSlot(id: string, bands: EqBands) {
    if (isSlot(id)) this.finishBands(id, bands);
  }

  async refresh(id: string) {
    const before = this.get(id);
    if (!before || before.saving) return false;
    const latest = (await this.api.list()).find((preset) => preset.id === id);
    const current = this.get(id);
    // An older list response cannot replace a save or a metadata update.
    if (
      !latest ||
      !current ||
      current.saving ||
      current.preset !== before.preset ||
      latest.revision < current.preset.revision
    )
      return false;
    if (latest.revision === current.preset.revision) return true;
    const pending =
      !sameBands(current.completed, current.preset.bands) ||
      !sameBands(current.draft, current.completed);
    if (pending || current.error === "conflict") {
      this.update(id, { preset: latest, error: "conflict" });
    } else {
      this.update(id, entry(latest));
    }
    return true;
  }

  remove(id: string) {
    const entries = this.state.entries.filter(({ preset }) => preset.id !== id);
    this.publish({
      entries,
      selected:
        this.state.selected === id
          ? (entries[0]?.preset.id ?? null)
          : this.state.selected,
    });
  }

  previewBand(id: string, index: number, change: BandPatch) {
    const current = this.get(id);
    if (!current) return;
    const original = current.draft[index];
    if (!original) return;
    const bands: EqBands = [...current.draft];
    bands[index] = { ...original, ...change };
    if (!sameBands(current.draft, bands)) this.edit(id, { draft: bands });
  }

  cancelGesture(id: string) {
    const current = this.get(id);
    if (!current || sameBands(current.draft, current.completed)) return false;
    this.edit(id, { draft: current.completed });
    return true;
  }

  finish(id: string) {
    const current = this.get(id);
    if (current) this.finishBands(id, current.draft);
  }

  private finishBands(id: string, bands: EqBands, history?: EqBands[]) {
    const current = this.get(id);
    if (!current || sameBands(current.completed, bands)) return;
    this.edit(id, {
      draft: bands,
      completed: bands,
      history: history ?? [...current.history.slice(-63), current.completed],
    });
    void this.flush(id);
  }

  // REF-029: Restaurar volta às bandas de referência e encerra o histórico da
  // sessão; o Desfazer só reaparece com uma nova edição e não traz de volta o
  // que foi restaurado.
  restore(id: string) {
    const current = this.get(id);
    if (!current) return;
    // Já na referência (por exemplo, 0 → 3 → 0): só encerra o histórico, sem
    // gravar de novo.
    if (sameBands(current.completed, current.baseline)) {
      this.edit(id, { draft: current.baseline, history: [] });
      return;
    }
    this.finishBands(id, current.baseline, []);
  }

  undo(id: string) {
    const current = this.get(id);
    const previous = current?.history.at(-1);
    if (!current || !previous) return;
    this.edit(id, {
      draft: previous,
      completed: previous,
      history: current.history.slice(0, -1),
    });
    void this.flush(id);
  }

  async retry(id: string, approvedRevision?: number) {
    const current = this.get(id);
    if (!current || current.saving || !current.error) return false;
    if (
      current.error === "conflict" &&
      approvedRevision !== current.preset.revision
    ) {
      return false;
    }
    this.update(id, { error: null });
    await this.flush(id);
    return !this.get(id)?.error;
  }

  private async flush(id: string) {
    const current = this.get(id);
    if (
      !current ||
      current.preset.origin !== "custom" ||
      current.saving ||
      current.error ||
      sameBands(current.completed, current.preset.bands)
    )
      return;
    this.update(id, { saving: true });
    try {
      const preset = await this.api.edit({
        preset: eqKey(current.preset),
        bands: current.completed,
      });
      this.update(id, { preset, saving: false });
      await this.flush(id);
    } catch (reason) {
      this.update(id, {
        saving: false,
        error: staleEq(reason) ? "conflict" : "failed",
      });
    }
  }
}
