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
import { canRetrySafety } from "../safety-state.ts";
import { canChangeMemory, saveOutcome } from "./memory-state.ts";
import { isSlot, sameBands, type EqualizerLibrary } from "./model.ts";

/** Intervalo mínimo entre duas escritas durante um ajuste contínuo. */
const WRITE_INTERVAL = 180;
const OBSERVE_INTERVAL = 2000;
/** Intervalo entre as novas leituras de um headset que não respondeu. */
const RECOVER_INTERVAL = 10_000;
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
  /** Nenhuma leitura terminou ainda nesta conexão. */
  unread: boolean;
  /** Operação que bloqueia o editor e os menus dos slots. */
  busy: "read" | "activate" | "restore" | "save" | "preview" | null;
  /** Slot em uso confirmado; nulo quando nem a releitura pôde confirmá-lo. */
  inUse: number | null;
  /** Slot que o headset está passando a usar, ainda sem confirmação. */
  activating: number | null;
  /** Troca que não aconteceu: `slot` foi pedido e `inUse` continua em uso.
   * Nulo em `inUse`: o slot em uso é desconhecido. `moved`: o headset passou a
   * outro slot antes do envio. */
  notActivated: { slot: number; inUse: number | null; moved?: true } | null;
  error: Text | null;
  /** Slot cuja gravação a releitura acabou de confirmar. */
  saved: number | null;
  /** Slot cuja gravação não foi confirmada e pode ser pedida de novo. */
  failed: number | null;
  /** Preset em prévia e o slot que o toca (REF-060). */
  preview: { slot: number; id: string } | null;
  /** Outros ajustes que a gravação global também levaria, à espera do aceite. */
  confirming: { slot: number; pending: SavePending } | null;
};

type Intent =
  | { kind: "activate"; slot: number }
  | { kind: "apply"; slot: number; bands: EqBands }
  | { kind: "restore" }
  | { kind: "save"; slot: number; accepted: SavePending }
  | { kind: "preview"; slot: number; bands: EqBands; preset: string }
  | { kind: "end_preview" }
  | { kind: "restore_preview" }
  | { kind: "keep_preview" };

const notApplied: Text =
  "A alteração não foi aplicada. O editor mostra os valores lidos do headset.";

const notConfirmed: Text = "Não foi possível confirmar a alteração.";

const nothing: SavePending = { native: [], slots: [] };

export const slotNumber = (slot: number) => String(slot).padStart(2, "0");

/**
 * Memória do headset aberta no equalizador (REF-013/017), por conexão. O slot
 * aberto no editor é o slot em uso (REF-056): abrir outro ativa-o no headset, e
 * uma troca pelo botão do headset leva o editor junto. Editar um slot escreve
 * no banco ativo do headset, uma escrita por vez e sempre com o valor mais
 * recente; gravar é uma ação à parte. O que a tela mostra vem da releitura: uma
 * escrita não confirmada devolve o editor aos valores lidos.
 *
 * A prévia (REF-060) toca o preset aberto no slot em uso e acompanha o editor.
 * O backend guarda as bandas do slot e as devolve ao sair da tela ou fechar o
 * Alloy; aqui, `memory` mostra sempre o slot como ele fica depois da prévia.
 */
export class SlotSession {
  private state: SlotState = {
    snapshot: null,
    memory: null,
    names: [null, null, null],
    unread: true,
    busy: null,
    inUse: null,
    activating: null,
    notActivated: null,
    error: null,
    saved: null,
    failed: null,
    preview: null,
    confirming: null,
  };
  private listeners = new Set<() => void>();
  private observing: Promise<void> | null = null;
  private draining: Promise<void> | null = null;
  /** Última edição de cada slot ainda não confirmada no headset. */
  private wanted = new Map<number, EqBands>();
  /** Escritas da prévia em andamento. */
  private playing: Promise<void> | null = null;
  /** O que a prévia confirmou por último no headset. */
  private heard: { id: string; bands: EqBands } | null = null;
  /** Preset clicado durante outra operação, que toca quando ela terminar. */
  private asked: string | null = null;
  /** A base estava bloqueada na última vez que a tela pediu a leitura. */
  private blocked = false;
  private lastWrite = -Infinity;
  private lastRead = -Infinity;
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
    const unfollow = this.library.subscribe(() => this.tune());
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
      unfollow();
      // A próxima sessão abre o slot devolvido no lugar deste preset.
      if (this.state.preview) this.library.leftPreview = this.state.preview.id;
      // No headset, o backend devolve o slot ao sair da tela.
      if (this.demo && this.state.preview)
        void Promise.resolve(this.playing)
          .then(() => this.send({ kind: "end_preview" }))
          .catch(() => {});
      clearInterval(timer);
      clearTimeout(this.savedTimer);
    };
  }

  /**
   * REF-012: lê a memória ao abrir a tela. Se a janela estava oculta ou o
   * headset não respondeu, lê de novo quando ela volta e, aberta, de tempos em
   * tempos. Só leituras, que não escrevem nem tocam nada no headset.
   */
  load(blocked = false) {
    // REF-068: liberada na mesma conexão, a base volta a responder.
    let released = this.blocked && !blocked;
    this.blocked = blocked;
    let timer: ReturnType<typeof setTimeout> | undefined;
    // Depois dos outros efeitos da tela: um deles informa ao backend que o
    // Equalizador está aberto, sem o que a leitura é recusada.
    const read = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        if (document.visibilityState !== "visible") return;
        if (this.state.unread || released) void this.read();
        else this.observe(true);
        released = false;
      });
    };
    read();
    document.addEventListener("visibilitychange", read);
    window.addEventListener("focus", read);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", read);
      window.removeEventListener("focus", read);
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

  /** A memória mudou durante a última leitura: é preciso reler. */
  private get stale() {
    return this.state.snapshot?.availability === "stale";
  }

  /** A última leitura não chegou ao headset e pode ser repetida sem perguntar.
   * Uma falha de comunicação, um acesso negado ou outro programa com o headset
   * esperam o usuário. */
  private get lapsed() {
    const { snapshot } = this.state;
    return (
      snapshot !== null &&
      [
        "temporarily_unavailable",
        "inconclusive_identity",
        "disconnected",
      ].includes(snapshot.availability) &&
      !canRetrySafety(snapshot.physicalSafety)
    );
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
    let { memory } = snapshot;
    const { preview } = snapshot;
    if (memory && preview?.live) {
      const slots: EqMemory["slots"] = [...memory.slots];
      const banks = slots[preview.slot - 1]!;
      slots[preview.slot - 1] = {
        ...banks,
        active: { ...banks.active, bands: preview.original },
      };
      memory = { ...memory, slots };
    }
    const { inUse, notActivated } = this.state;
    this.publish({
      snapshot,
      memory: memory ?? this.state.memory,
      inUse: memory?.activeSlot ?? inUse,
      // O aviso cita o slot que continuava em uso: outra leitura o encerra.
      notActivated:
        memory && notActivated?.inUse !== memory.activeSlot
          ? null
          : notActivated,
    });
    if (!memory) return;
    this.sync();
    if (!snapshot.preview) this.reopen();
    if (this.writable) this.follow();
  }

  /** Depois de sair da tela durante uma prévia, abre o slot em uso no lugar do
   * preset, que não toca mais. Outro preset escolhido depois fica aberto. */
  private reopen() {
    const { leftPreview } = this.library;
    this.library.leftPreview = null;
    if (
      leftPreview &&
      leftPreview === this.library.snapshot().selected &&
      this.state.inUse
    )
      this.show(this.state.inUse);
  }

  /** Mostra no editor o slot em uso, se um slot estiver aberto. */
  private follow() {
    const { selected } = this.library.snapshot();
    const { inUse, activating } = this.state;
    if (inUse && !activating && selected && isSlot(selected)) this.show(inUse);
  }

  private show(slot: number) {
    const { selected } = this.library.snapshot();
    const id = `${this.prefix}${slot}`;
    if (selected === id) return;
    // Um ajuste ainda em andamento já soou no headset: fica no slot que sai.
    if (selected && isSlot(selected)) this.library.finish(selected);
    this.library.select(id);
  }

  /**
   * Abre as bandas do slot e passa a usá-lo no headset. Quando o headset não
   * aceita alterações, só mostra as bandas.
   */
  open = async (slot: number) => {
    if (!this.live || this.state.busy) return;
    const { preview } = this.state;
    this.show(slot);
    if (preview && slot === this.state.inUse) await this.endPreview();
    else if (this.stale || (this.writable && slot !== this.state.inUse))
      await this.activate(slot);
  };

  /** Leva as bandas de um preset ao slot em uso e abre esse slot. */
  applyPreset(slot: number, bands: EqBands) {
    if (!this.writable || this.state.busy || slot !== this.state.inUse) return;
    this.library.applyToSlot(`${this.prefix}${slot}`, bands);
    this.show(slot);
  }

  /** Um clique no preset: abre-o no editor e o toca no slot em uso. */
  listen(id: string) {
    this.library.leftPreview = null;
    this.library.select(id);
    this.asked = id;
    this.play();
  }

  private play() {
    const id = this.asked;
    const { busy, inUse, snapshot, preview, confirming } = this.state;
    // O aceite da gravação vem antes: a prévia impediria gravar.
    if (!id || busy || confirming || !this.live) return;
    this.asked = null;
    if (preview) return this.tune();
    // Uma prévia interrompida espera a decisão do usuário.
    if (!this.writable || !inUse || snapshot?.preview) return;
    if (this.library.snapshot().selected !== id) return;
    clearTimeout(this.savedTimer);
    this.publish({
      preview: { slot: inUse, id },
      error: null,
      notActivated: null,
      saved: null,
      failed: null,
    });
    this.tune();
  }

  /** Preset aberto no editor, que a prévia toca com as edições em andamento. */
  private get opened() {
    const { selected } = this.library.snapshot();
    return selected && !isSlot(selected)
      ? this.library.get(selected)
      : undefined;
  }

  /** A prévia segue o editor: outro preset ou outra banda mudam o som. */
  private tune() {
    const { preview, busy } = this.state;
    const entry = this.opened;
    if (!preview || !entry || busy || !this.live) return;
    if (preview.id !== entry.preset.id)
      this.publish({ preview: { ...preview, id: entry.preset.id } });
    if (this.playing || this.hears(entry)) return;
    this.playing = this.perform().finally(() => {
      this.playing = null;
      this.tune();
    });
  }

  private hears({ preset, draft }: { preset: { id: string }; draft: EqBands }) {
    return this.heard?.id === preset.id && sameBands(this.heard.bands, draft);
  }

  private async perform() {
    await Promise.resolve();
    // A última edição do slot faz parte do que a prévia devolve depois.
    await this.draining;
    let retried = false;
    for (;;) {
      // Sem nada novo a tocar, quem espera a prévia não aguarda o intervalo.
      const current = this.opened;
      if (current && this.hears(current)) return;
      const wait = this.lastWrite + WRITE_INTERVAL - performance.now();
      if (wait > 0) await new Promise((resolve) => setTimeout(resolve, wait));
      await this.observing;
      const { preview, busy, inUse } = this.state;
      const entry = this.opened;
      if (!this.live || busy || !preview || !entry || this.hears(entry)) return;
      // A releitura mostrou outra alteração no slot: só o usuário decide.
      if (this.state.snapshot?.preview?.live === false) {
        this.heard = null;
        this.publish({ preview: null });
        return;
      }
      if (inUse !== preview.slot) {
        // Nada tocou ainda: a prévia começa no slot que o headset passou a usar.
        if (this.state.snapshot?.preview || !inUse)
          return void this.endPreview();
        this.publish({ preview: { ...preview, slot: inUse } });
      }
      if (await this.hear(entry)) {
        retried = false;
        continue;
      }
      // Uma operação já em espera cuida da prévia, inclusive de encerrá-la.
      if (!this.live || this.state.busy) return;
      const unsent =
        this.state.snapshot?.availability === "stale" &&
        !this.state.snapshot.recovery?.interrupted;
      if (unsent && !retried && (await this.reread())) {
        retried = true;
        continue;
      }
      await this.endPreview(notConfirmed);
      return;
    }
  }

  /** Leva ao slot em uso as bandas do preset; falso se não foi confirmado. */
  private async hear({
    preset,
    draft,
  }: {
    preset: { id: string; name: string };
    draft: EqBands;
  }) {
    this.lastWrite = performance.now();
    let next: EqMemorySnapshot;
    try {
      next = await this.send({
        kind: "preview",
        slot: this.state.preview!.slot,
        bands: draft,
        preset: preset.name,
      });
    } catch {
      return false;
    }
    if (next.availability !== "available" || !next.preview?.live) {
      this.publish({ snapshot: next });
      return false;
    }
    this.heard = { id: preset.id, bands: draft };
    this.accept(next);
    return true;
  }

  /** Devolve ao slot as bandas de antes da prévia e o abre no editor. */
  endPreview = async (reason: Text | null = null) => {
    // Chamada pela própria escrita da prévia, que já terminou o que fazia.
    if (reason) this.playing = null;
    await this.run("preview", async () => {
      await this.giveBack();
      if (reason && this.state.snapshot?.availability === "available")
        this.publish({ error: reason });
    });
    if (this.live && this.writable && this.state.inUse)
      this.show(this.state.inUse);
  };

  /** Devolve as bandas de uma prévia interrompida, a pedido do usuário. */
  restorePreview = () =>
    this.run("restore", async () => {
      if (!(await this.giveBack("restore_preview")))
        this.publish({ error: notConfirmed });
      else if (this.live && this.state.inUse) this.show(this.state.inUse);
    });

  private async giveBack(
    kind: "end_preview" | "restore_preview" = "end_preview",
  ) {
    let next: EqMemorySnapshot | null = null;
    try {
      next = await this.send({ kind });
    } catch {
      // Tratado abaixo como devolução não confirmada.
    }
    this.heard = null;
    this.publish({ preview: null });
    if (next) this.accept(next);
    // Só leitura: mostra em que estado o headset ficou.
    if (next?.availability !== "available") {
      const interrupted = next?.preview ?? null;
      if (!(await this.reread()) && this.state.snapshot && interrupted)
        this.publish({
          snapshot: { ...this.state.snapshot, preview: interrupted },
        });
    }
    const { snapshot } = this.state;
    return snapshot?.availability === "available" && !snapshot.preview;
  }

  /** "Aplicar ao slot" durante a prévia: o slot fica com o preset, sem gravar. */
  keepPreview = (id?: string) => {
    if (this.state.busy) return;
    if (id) this.library.select(id);
    return this.run("preview", async () => {
      const { preview } = this.state;
      const entry = this.opened;
      if (!preview || !entry) return;
      const { draft } = entry;
      let next: EqMemorySnapshot | null = null;
      if (this.hears(entry) || (await this.hear(entry)))
        next = await this.send({ kind: "keep_preview" }).catch(() => null);
      if (next?.availability !== "available") {
        await this.giveBack();
        this.publish({ error: notConfirmed });
        return;
      }
      this.heard = null;
      this.publish({ preview: null });
      // Uma edição comum, que o Desfazer reverte; ela já está no headset.
      const target = `${this.prefix}${preview.slot}`;
      this.library.applyToSlot(target, draft);
      this.show(preview.slot);
      this.accept(next);
    });
  };

  /** Compara a prévia com a última leitura feita fora dela. */
  private settle() {
    const { preview, snapshot, busy, inUse } = this.state;
    if (busy || !this.live) return;
    const known = snapshot?.preview;
    const available = snapshot?.availability === "available";
    if (preview && this.heard && (known ? !known.live : available)) {
      // Interrompida, ou já devolvida enquanto a janela estava oculta.
      this.heard = null;
      this.publish({ preview: null });
      if (!known && inUse) this.show(inUse);
    } else if (
      // Sem dono depois de uma recarga, sem leitura ou com o botão do headset.
      (preview ?? known?.live) &&
      (!preview || !available || inUse !== preview.slot)
    ) {
      void this.endPreview();
    }
  }

  /** Acompanha o slot em uso; depois de uma leitura instável ou sem resposta,
   * lê tudo de novo. `returning`: a janela acabou de voltar. */
  private observe(returning = false) {
    const { device, state } = this;
    const due =
      returning || performance.now() - this.lastRead >= RECOVER_INTERVAL;
    if (
      !device ||
      this.demo ||
      !(
        ["available", "stale"].includes(state.snapshot?.availability ?? "") ||
        (this.lapsed && due)
      ) ||
      state.busy ||
      state.confirming ||
      this.draining ||
      this.playing ||
      this.observing
    )
      return;
    this.lastRead = performance.now();
    this.observing = this.api
      .read(device.id, device.generation, true)
      .then(
        (next) => this.live && this.accept(next),
        (reason: unknown) =>
          this.publish({ snapshot: null, error: this.api.errorText(reason) }),
      )
      .then(() => {
        this.observing = null;
        if (!this.playing) this.settle();
      });
  }

  private async refresh() {
    const { device } = this;
    if (!device) return;
    await this.observing;
    this.lastRead = performance.now();
    this.accept(await this.api.read(device.id, device.generation));
  }

  private async send(intent: Intent): Promise<EqMemorySnapshot> {
    const { device, state } = this;
    // O backend sabe o que devolver, mesmo sem uma leitura atual aqui.
    const revision =
      intent.kind === "end_preview" || intent.kind === "restore_preview"
        ? 0
        : state.snapshot?.revision;
    if (!device || revision == null || !state.memory)
      throw new Error("a memória do headset não foi lida");
    if (this.demo) {
      if (intent.kind === "restore" || intent.kind === "restore_preview")
        throw new Error("sem uso na simulação");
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
    // Só o slot em uso recebe edições; o editor volta aos valores lidos.
    if (slot !== this.state.inUse) return this.sync([slot]);
    this.wanted.set(slot, bands);
    if (
      this.state.error ||
      this.state.notActivated ||
      this.state.failed ||
      this.state.saved === slot
    )
      this.publish({
        error: null,
        notActivated: null,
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
      // O headset passou a outro slot antes do envio: a edição não segue para
      // um slot que não está mais em uso, e a tela avisa que ela não valeu.
      if (slot !== this.state.inUse) {
        this.wanted.delete(slot);
        this.sync([slot]);
        this.publish({ error: notApplied });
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
      // em uso): nada saiu do Alloy. Relê e, se o slot editado continua em uso e
      // não mudou por fora, envia a edição uma única vez sobre a leitura nova.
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
    this.publish({
      busy,
      error: null,
      notActivated: null,
      saved: null,
      failed: null,
    });
    try {
      await this.draining;
      await this.playing;
      await this.observing;
      // Uma edição que falhou agora já trocou a leitura e explicou o motivo.
      if (busy === "read" || busy === "preview" || !this.state.error)
        await work();
    } catch (reason) {
      this.publish({ error: this.api.errorText(reason) });
    } finally {
      this.publish({ busy: null });
      this.play();
    }
  }

  read = async () => {
    await this.run("read", async () => {
      try {
        await this.refresh();
      } catch (reason) {
        this.publish({ snapshot: null });
        throw reason;
      } finally {
        this.publish({ unread: false });
      }
    });
    this.settle();
  };

  private async activate(slot: number) {
    this.publish({ activating: slot });
    await this.run("activate", () => this.change(slot));
    this.publish({ activating: null });
    // Sem a troca, o editor volta ao slot em uso.
    if (this.writable || this.state.notActivated) this.follow();
  }

  private async change(slot: number) {
    const before = this.state.inUse;
    // O slot em prévia recebe as bandas de volta antes da troca.
    if (this.state.preview) {
      if (!(await this.giveBack())) return this.reportChange(slot, before);
      if (this.state.inUse === slot) return;
    }
    // Depois de uma leitura instável, a troca só sai com uma releitura
    // confirmada, que pode mostrar o slot já em uso ou só permitir ver.
    if (this.stale) {
      if (!(await this.reread())) return this.reportChange(slot, before);
      if (this.state.inUse === slot || !this.writable) return;
    }
    try {
      const next = await this.send({ kind: "activate", slot });
      this.accept(next);
      if (next.availability === "available") return;
    } catch {
      // Tratado abaixo como troca não confirmada.
    }
    // Só leitura, sem repetir a troca: mostra em que slot o headset ficou.
    await this.reread();
    this.reportChange(slot, before);
  }

  /** Relê a memória e diz se a leitura foi confirmada. */
  private async reread() {
    try {
      await this.refresh();
    } catch {
      this.publish({ snapshot: null });
    }
    return this.state.snapshot?.availability === "available";
  }

  /** Avisa que a troca não aconteceu, conforme a última leitura. */
  private reportChange(slot: number, before: number | null) {
    const confirmed = this.state.snapshot?.availability === "available";
    const inUse = confirmed ? this.state.inUse : null;
    this.publish({
      inUse,
      notActivated:
        inUse === slot
          ? null
          : inUse && before && inUse !== before
            ? { slot, inUse, moved: true }
            : { slot, inUse },
    });
  }

  restore = () => this.run("restore", () => this.apply({ kind: "restore" }));

  private async apply(intent: Intent) {
    const next = await this.send(intent);
    this.accept(next);
    if (next.availability === "available") return;
    // Só leitura: mostra em que estado o headset ficou.
    if (!next.recovery?.interrupted) await this.refresh();
    if (this.state.snapshot?.availability === "available")
      this.publish({ error: notConfirmed });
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

  cancelSave = () => {
    this.publish({ confirming: null });
    this.play();
  };
}
