import type {
  DeviceSnapshot,
  EqBands,
  EqMemory,
  EqMemoryIntent,
  EqMemorySnapshot,
  EqPhysicalIntent,
  SavePending,
} from "../../../lib/contracts.ts";
import type { Text } from "../../../lib/i18n";
import { canChangeMemory, saveOutcome } from "./memory-state.ts";
import { sameBands, type EqualizerLibrary } from "./model.ts";

/** Intervalo mínimo entre duas escritas durante um ajuste contínuo. */
const WRITE_INTERVAL = 180;
const OBSERVE_INTERVAL = 2000;
/** Tempo em que "Gravado" fica no cartão depois da releitura. */
const SAVED_TIME = 4000;

export type SlotNames = (string | null)[];

export type SlotApi = {
  read: (
    id: string,
    generation: number,
    observe?: boolean,
  ) => Promise<EqMemorySnapshot>;
  change: (
    id: string,
    generation: number,
    hidGeneration: number,
    revision: number,
    intent: EqPhysicalIntent,
  ) => Promise<EqMemorySnapshot>;
  simulate: (
    id: string,
    generation: number,
    revision: number,
    intent: EqMemoryIntent,
  ) => Promise<EqMemorySnapshot>;
  names: (id: string) => Promise<SlotNames>;
  rename: (id: string, slot: number, name: string | null) => Promise<SlotNames>;
  errorText: (reason: unknown) => Text;
};

export type SlotState = {
  snapshot: EqMemorySnapshot | null;
  /** Última leitura completa confirmada nesta conexão. */
  memory: EqMemory | null;
  names: SlotNames;
  /** Operação que bloqueia o editor e os menus dos slots. */
  busy: "read" | "activate" | "restore" | "save" | null;
  error: Text | null;
  /** Slot cuja gravação a releitura acabou de confirmar. */
  saved: number | null;
  /** Slot cuja gravação não foi confirmada e pode ser pedida de novo. */
  failed: number | null;
  /** Outros ajustes que a gravação global também levaria, à espera do aceite. */
  confirming: { slot: number; pending: SavePending } | null;
};

type Intent =
  | { kind: "activate"; slot: number }
  | { kind: "apply"; slot: number; bands: EqBands }
  | { kind: "restore" }
  | { kind: "save"; slot: number; accepted: SavePending };

const notApplied: Text =
  "A alteração não foi aplicada. O editor mostra os valores lidos do headset.";

const nothing: SavePending = { native: [], slots: [] };

export const slotNumber = (slot: number) => String(slot).padStart(2, "0");

/**
 * Memória do headset aberta no equalizador (REF-013/017), por conexão. Editar
 * um slot escreve no banco ativo do headset, uma escrita por vez e sempre com o
 * valor mais recente; gravar é uma ação à parte. O que a tela mostra vem da
 * releitura: uma escrita não confirmada devolve o editor aos valores lidos.
 */
export class SlotSession {
  private state: SlotState = {
    snapshot: null,
    memory: null,
    names: [null, null, null],
    busy: null,
    error: null,
    saved: null,
    failed: null,
    confirming: null,
  };
  private listeners = new Set<() => void>();
  private observing: Promise<void> | null = null;
  private draining: Promise<void> | null = null;
  /** Última edição de cada slot ainda não confirmada no headset. */
  private wanted = new Map<number, EqBands>();
  private lastWrite = -Infinity;
  private live = false;
  private savedTimer: ReturnType<typeof setTimeout> | undefined;
  readonly prefix: string;
  private readonly library: EqualizerLibrary;
  private readonly device: DeviceSnapshot | undefined;
  private readonly demo: boolean;
  private readonly api: SlotApi;

  constructor(
    library: EqualizerLibrary,
    device: DeviceSnapshot | undefined,
    demo: boolean,
    api: SlotApi,
  ) {
    this.library = library;
    this.device = device;
    this.demo = demo;
    this.api = api;
    this.prefix = `slot:${device?.id}:${device?.generation}:${device?.hidGeneration}:`;
  }

  snapshot = () => this.state;
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  private publish(patch: Partial<SlotState>) {
    this.state = { ...this.state, ...patch };
    this.listeners.forEach((listener) => listener());
  }

  start() {
    this.live = true;
    const unsubscribe = this.library.onSlotEdit((id, bands) => {
      const slot = this.slotOf(id);
      if (slot) this.edit(slot, bands);
    });
    if (this.device)
      this.api.names(this.device.id).then(
        (names) => this.setNames(names),
        // Sem os nomes locais, os cartões mostram os nomes lidos do headset.
        () => {},
      );
    const timer = setInterval(() => {
      if (document.visibilityState === "visible") this.observe();
    }, OBSERVE_INTERVAL);
    return () => {
      this.live = false;
      unsubscribe();
      clearInterval(timer);
      clearTimeout(this.savedTimer);
    };
  }

  /** Número do slot desta conexão que a entrada da biblioteca representa. */
  slotOf(id: string | null | undefined) {
    return id?.startsWith(this.prefix)
      ? Number(id.slice(this.prefix.length))
      : null;
  }

  /** O headset aceita alterações com a última leitura. */
  get writable() {
    const { snapshot } = this.state;
    if (snapshot?.availability !== "available" || !this.state.memory)
      return false;
    return this.demo || canChangeMemory(snapshot);
  }

  private setNames(names: SlotNames) {
    this.publish({ names });
    this.sync();
  }

  async rename(slot: number, name: string | null) {
    if (this.device)
      this.setNames(await this.api.rename(this.device.id, slot, name));
  }

  /** Leva a memória confirmada às entradas dos slots no editor. */
  private sync(failed: number[] = []) {
    const { memory, names } = this.state;
    if (!memory) return;
    this.library.syncSlots(
      this.prefix,
      memory.slots.map(({ active, saved }, index) => ({
        name: names[index] ?? active.name,
        active: active.bands,
        saved: saved.bands,
        // A edição ainda a caminho do headset vale mais que esta leitura.
        draft: failed.includes(index + 1)
          ? "reset"
          : this.wanted.has(index + 1)
            ? "keep"
            : "follow",
      })),
    );
  }

  private accept(snapshot: EqMemorySnapshot) {
    this.publish({
      snapshot,
      memory: snapshot.memory ?? this.state.memory,
    });
    if (snapshot.memory) this.sync();
  }

  private observe() {
    const { device, state } = this;
    if (
      !device ||
      this.demo ||
      !state.memory ||
      !["available", "stale"].includes(state.snapshot?.availability ?? "") ||
      state.busy ||
      state.confirming ||
      this.draining ||
      this.observing
    )
      return;
    this.observing = this.api
      .read(device.id, device.generation, true)
      .then(
        (next) => this.live && this.accept(next),
        (reason: unknown) =>
          this.publish({ snapshot: null, error: this.api.errorText(reason) }),
      )
      .then(() => {
        this.observing = null;
      });
  }

  private async refresh() {
    const { device } = this;
    if (!device) return;
    await this.observing;
    this.accept(await this.api.read(device.id, device.generation));
  }

  private async send(intent: Intent): Promise<EqMemorySnapshot> {
    const { device, state } = this;
    const revision = state.snapshot?.revision;
    if (!device || revision == null || !state.memory)
      throw new Error("a memória do headset não foi lida");
    if (this.demo) {
      if (intent.kind === "restore") throw new Error("sem uso na simulação");
      return this.api.simulate(
        device.id,
        device.generation,
        revision,
        intent.kind === "apply"
          ? {
              kind: "apply",
              slot: intent.slot,
              values: {
                name: state.memory.slots[intent.slot - 1]!.active.name,
                bands: intent.bands,
              },
            }
          : intent,
      );
    }
    if (device.hidGeneration == null)
      throw new Error("a conexão HID não foi identificada");
    return this.api.change(
      device.id,
      device.generation,
      device.hidGeneration,
      revision,
      intent.kind === "apply"
        ? { kind: "apply_bands", slot: intent.slot, bands: intent.bands }
        : intent,
    );
  }

  private edit(slot: number, bands: EqBands) {
    if (!this.writable || this.state.busy) return;
    this.wanted.set(slot, bands);
    if (this.state.error || this.state.failed || this.state.saved === slot)
      this.publish({
        error: null,
        failed: null,
        saved: this.state.saved === slot ? null : this.state.saved,
      });
    this.draining ??= this.drain().finally(() => {
      this.draining = null;
    });
  }

  private async drain() {
    // Agrupa as mudanças do mesmo instante (ajuste e soltura) numa escrita.
    await Promise.resolve();
    let retried = false;
    while (this.wanted.size) {
      const wait = this.lastWrite + WRITE_INTERVAL - performance.now();
      if (wait > 0) await new Promise((resolve) => setTimeout(resolve, wait));
      await this.observing;
      const [slot, bands] = this.wanted.entries().next().value!;
      const known = this.state.memory?.slots[slot - 1]?.active.bands;
      if (known && sameBands(known, bands)) {
        this.wanted.delete(slot);
        // Uma leitura feita durante a edição pode ter trocado a referência.
        this.sync();
        continue;
      }
      this.lastWrite = performance.now();
      let next: EqMemorySnapshot | null = null;
      try {
        next = await this.send({ kind: "apply", slot, bands });
      } catch {
        // Tratado abaixo como escrita não confirmada.
      }
      if (next?.availability === "available" && next.memory) {
        if (this.wanted.get(slot) === bands) this.wanted.delete(slot);
        retried = false;
        this.accept(next);
        continue;
      }
      if (next) this.publish({ snapshot: next });
      if (!this.live) {
        this.wanted.clear();
        return;
      }
      // Conflito antes do envio (por exemplo, o botão do headset trocou o slot
      // em uso): nada saiu do Alloy. Relê e, se o slot editado não mudou por
      // fora, envia a edição uma única vez sobre a leitura nova.
      const unsent =
        next?.availability === "stale" && !next.recovery?.interrupted;
      try {
        await this.refresh();
      } catch {
        this.publish({ snapshot: null });
      }
      const now = this.state.memory?.slots[slot - 1]?.active.bands;
      if (
        unsent &&
        !retried &&
        this.writable &&
        known &&
        now &&
        sameBands(known, now)
      ) {
        retried = true;
        continue;
      }
      const lost = [slot, ...this.wanted.keys()];
      this.wanted.clear();
      this.sync(lost);
      if (this.state.snapshot?.availability === "available")
        this.publish({ error: notApplied });
      return;
    }
  }

  /** Uma operação por vez, depois da última edição chegar ao headset. */
  private async run(
    busy: NonNullable<SlotState["busy"]>,
    work: () => Promise<void>,
  ) {
    if (!this.device || this.state.busy) return;
    clearTimeout(this.savedTimer);
    this.publish({ busy, error: null, saved: null, failed: null });
    try {
      await this.draining;
      await this.observing;
      // Uma edição que falhou agora já trocou a leitura e explicou o motivo.
      if (busy === "read" || !this.state.error) await work();
    } catch (reason) {
      this.publish({ error: this.api.errorText(reason) });
    } finally {
      this.publish({ busy: null });
    }
  }

  read = () =>
    this.run("read", async () => {
      try {
        await this.refresh();
      } catch (reason) {
        this.publish({ snapshot: null });
        throw reason;
      }
    });

  activate = (slot: number) =>
    this.run("activate", () => this.apply({ kind: "activate", slot }));

  restore = () => this.run("restore", () => this.apply({ kind: "restore" }));

  private async apply(intent: Intent) {
    const next = await this.send(intent);
    this.accept(next);
    if (next.availability === "available") return;
    // Só leitura: mostra em que estado o headset ficou.
    if (!next.recovery?.interrupted) await this.refresh();
    if (this.state.snapshot?.availability === "available")
      this.publish({ error: "Não foi possível confirmar a alteração." });
  }

  save = (slot: number, accepted: SavePending = nothing) =>
    this.run("save", async () => {
      this.publish({ confirming: null });
      const next = await this.send({ kind: "save", slot, accepted });
      this.accept(next);
      if (next.saveBlock === "confirmation_required" && next.savePending) {
        this.publish({ confirming: { slot, pending: next.savePending } });
        return;
      }
      if (next.saveBlock === "not_persisted") {
        this.publish({ failed: slot });
        return;
      }
      const outcome = saveOutcome(next);
      if (outcome === "confirmed") {
        this.publish({ saved: slot });
        this.savedTimer = setTimeout(
          () => this.publish({ saved: null }),
          SAVED_TIME,
        );
      } else if (outcome === "aborted") {
        this.publish({ failed: slot });
        await this.refresh();
      }
    });

  cancelSave = () => this.publish({ confirming: null });
}
