import {
  AudioLines,
  FileInput,
  Info,
  Plus,
  RotateCcw,
  Undo2,
  X,
} from "lucide-react";
import {
  useEffect,
  useEffectEvent,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type RefObject,
} from "react";
import { Button } from "../../../components/ui/button";
import type {
  DeviceSnapshot,
  EqBands,
  EqImportPreview,
  EqPreset,
} from "../../../lib/contracts";
import { editsText } from "../../../lib/escape-key";
import { errorText, useText, type Text } from "../../../lib/i18n";
import { useLate } from "../../../lib/wait";
import { SettingsDialog } from "../../settings/controls";
import { astroActivity } from "../client";
import {
  createEqPreset,
  deleteEqPreset,
  duplicateEqPreset,
  exportEqPreset,
  importAstroeq,
  listEqSlotNames,
  previewAstroeq,
  readEqMemory,
  changeEqMemory,
  renameEqPreset,
  renameEqSlot,
  simulateEqMemory,
} from "../equalizer-ipc";
import { AdvancedEditor, BasicEditor } from "./editor";
import { SlotMemory } from "./memory";
import { usbBlocked } from "../safety";
import { SlotSession, type SlotApi } from "./slot-session";
import { rangeKeys } from "../../../lib/range-gesture";
import { undoField, undoShortcut } from "./undo-key";
import {
  canUndo,
  copyName,
  eqKey,
  isSlot,
  sameBands,
  staleEq,
  type EqualizerLibrary,
} from "./model";
import { memoryReadable, previewAccess } from "./memory-state";
import { PresetMenu, type PresetAction } from "./preset-menu";
import { DeviceHeader } from "../../navigation/device-header";
import { AstroHeaderStatus, AstroWatched } from "../header-status";

const slotApi: SlotApi = {
  // O backend recusa a leitura antes de saber que o Equalizador está aberto.
  read: async (...request) => {
    await astroActivity();
    return readEqMemory(...request);
  },
  change: changeEqMemory,
  simulate: simulateEqMemory,
  names: listEqSlotNames,
  rename: renameEqSlot,
  errorText,
};

type Dialog =
  | { kind: "new"; bands: EqBands }
  | { kind: "rename" | "duplicate" | "delete"; preset: EqPreset }
  | { kind: "restore"; id: string }
  | { kind: "retry"; id: string; revision: number }
  | { kind: "switch"; id: string; next: string }
  | { kind: "import"; preview: EqImportPreview | null };

const dialogLabels = {
  new: "Novo preset",
  rename: "Renomear preset",
  duplicate: "Duplicar preset",
  delete: "Excluir preset",
  restore: "Restaurar parâmetros do preset",
  switch: "Edição do preset de fábrica",
  import: "Importar preset",
  retry: "Aplicar rascunho",
} as const satisfies Record<Dialog["kind"], Text>;

/**
 * REF-047: o EQ do A50 atua no canal Game. O aviso aparece só enquanto a
 * saída padrão do sistema é o canal Chat do próprio headset e some quando
 * deixa de ser. Não muda a saída nem afirma o que acontece no canal Chat.
 */
function ChannelNotice() {
  const t = useText();
  return (
    <p className="eq-channel-notice">
      <Info size={16} aria-hidden />
      {t(
        "A saída padrão do sistema é o canal Chat do headset. O equalizador atua no canal Game.",
      )}
    </p>
  );
}

export function EqualizerPage({
  library,
  heading,
  demo,
  device,
  active,
}: {
  library: EqualizerLibrary;
  heading: RefObject<HTMLHeadingElement | null>;
  demo: boolean;
  device?: DeviceSnapshot;
  active: boolean;
}) {
  const t = useText();
  const state = useSyncExternalStore(library.subscribe, library.snapshot);
  const current = state.entries.find(
    ({ preset }) => preset.id === state.selected,
  );
  const id = current?.preset.id;
  // Uma sessão da memória por conexão, acesso e visibilidade da tela: qualquer
  // mudança descarta a leitura anterior, que já não autoriza escritas.
  const connection = `${device?.id}:${device?.generation}:${device?.hidGeneration}:${device?.connection}:${device?.access}:${active}:${demo}`;
  const session = useMemo(
    () => new SlotSession(library, device, demo, slotApi),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- só a conexão renova a sessão
    [library, connection],
  );
  useEffect(() => session.start(), [session]);
  // Durante a espera da base (REF-064) a leitura só ficaria parada na fila.
  const connecting = device?.connecting === true;
  const readable = active && !connecting && memoryReadable(device, demo);
  // REF-068: ao bloquear ou liberar a base, a leitura anterior deixa de valer.
  const blocked = usbBlocked(device);
  useEffect(
    () => (readable ? session.load(blocked) : undefined),
    [session, readable, blocked],
  );
  const slots = useSyncExternalStore(session.subscribe, session.snapshot);
  const slotOpen = id !== undefined && isSlot(id);
  // Editar um slot escreve no headset: sem uma leitura atual que o permita, ou
  // durante uma operação, o editor só mostra os valores.
  const locked =
    slotOpen &&
    (session.slotOf(id) !== slots.inUse ||
      !session.writable ||
      slots.busy !== null);
  // "Aplicar ao slot" vale para o slot em uso, mesmo com um preset aberto.
  const targetSlot =
    session.writable && slots.busy === null ? slots.inUse : null;
  // REF-060: o rótulo ao lado do nome diz se o preset aberto está tocando.
  const listening = !slotOpen && slots.preview !== null;
  const access = previewAccess(device, demo, slots);
  const lateMemory = useLate(access === "unread");
  const latePresets = useLate(state.loading);
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Text | null>(null);
  const customList = useRef<HTMLDivElement>(null);
  const addButton = useRef<HTMLButtonElement>(null);
  const afterClose = useRef<string | null>(null);

  useEffect(() => {
    void library.load();
  }, [library]);
  useEffect(
    () => () => {
      if (id) library.cancelGesture(id);
    },
    [id, library, state.mode],
  );

  // REF-029: Ctrl+Z aciona o Desfazer com a mesma regra do botão; não age com
  // as Configurações, um diálogo ou um menu abertos, em outros campos de texto
  // nem durante um ajuste ainda em andamento. Nos campos numéricos do editor, o
  // desfazer nativo (pilha da página inteira) nunca roda.
  const onUndoKey = useEffectEvent((event: KeyboardEvent) => {
    if (!active || dialog || !undoShortcut(event, document)) return;
    if ((event.target as Element | null)?.closest?.(undoField))
      event.preventDefault();
    if (!current || locked || !canUndo(current)) return;
    // Ajuste em andamento: ponteiro pressionado no editor (fader ou ponto da
    // curva) ou tecla de ajuste mantida, mesmo que o valor tenha voltado ao
    // inicial; ou rascunho ainda não confirmado.
    const held = adjusting.current;
    if (held.pointers.size || held.keys.size) return;
    if (!sameBands(current.draft, current.completed)) return;
    event.preventDefault();
    library.undo(current.preset.id);
  });
  const adjusting = useRef({
    pointers: new Set<number>(),
    keys: new Set<string>(),
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => onUndoKey(event);
    // A soltura vale em qualquer ponto da janela (o arraste pode sair do
    // editor ou estar capturado pela curva).
    const release = (event: PointerEvent) =>
      adjusting.current.pointers.delete(event.pointerId);
    const reset = () => {
      adjusting.current.pointers.clear();
      adjusting.current.keys.clear();
    };
    window.addEventListener("keydown", listener);
    window.addEventListener("pointerup", release, true);
    window.addEventListener("pointercancel", release, true);
    window.addEventListener("blur", reset);
    return () => {
      window.removeEventListener("keydown", listener);
      window.removeEventListener("pointerup", release, true);
      window.removeEventListener("pointercancel", release, true);
      window.removeEventListener("blur", reset);
    };
  }, []);

  function open(next: Dialog) {
    setFailure(null);
    setName(
      next.kind === "duplicate"
        ? copyName(
            next.preset.name,
            t("Cópia de"),
            state.entries
              .filter(({ preset }) => !isSlot(preset.id))
              .map(({ preset }) => preset.name),
          )
        : next.kind === "rename"
          ? next.preset.name
          : "",
    );
    setDialog(next);
  }

  /** Abre um preset, que começa a tocar em prévia, ou um slot, que passa a ser
   * usado no headset. */
  function show(next: string) {
    const slot = session.slotOf(next);
    if (slot) void session.open(slot);
    else session.listen(next);
  }

  function choose(next: string) {
    if (
      current?.preset.origin === "factory" &&
      id &&
      // A edição de um slot já está no headset: sair dele não perde nada.
      !slotOpen &&
      !sameBands(current.completed, current.baseline)
    ) {
      if (next !== id) open({ kind: "switch", id, next });
    } else {
      show(next);
    }
  }

  async function loadFile() {
    setBusy(true);
    setFailure(null);
    try {
      const preview = await previewAstroeq();
      if (preview) open({ kind: "import", preview });
    } catch (reason) {
      setFailure(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  async function action(type: PresetAction, preset: EqPreset) {
    if (type !== "export") {
      open({ kind: type, preset });
      return;
    }
    setBusy(true);
    setFailure(null);
    try {
      await exportEqPreset(eqKey(preset));
    } catch (reason) {
      setFailure(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  async function prepareConflict(id: string) {
    setBusy(true);
    setFailure(null);
    try {
      if (await library.refresh(id)) {
        const current = library.get(id);
        if (current?.error === "conflict") {
          open({ kind: "retry", id, revision: current.preset.revision });
          return;
        }
      }
      setFailure(
        "Não foi possível obter a revisão do preset. Seu rascunho foi preservado.",
      );
    } catch (reason) {
      setFailure(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  /** Um preset novo abre como num clique: toca, se o headset permitir. */
  function add(preset: EqPreset) {
    library.accept(preset);
    session.listen(preset.id);
  }

  async function submit() {
    if (!dialog || busy) return;
    setBusy(true);
    setFailure(null);
    try {
      switch (dialog.kind) {
        case "new":
          add(await createEqPreset({ name, bands: dialog.bands }));
          break;
        case "duplicate":
          add(await duplicateEqPreset({ preset: eqKey(dialog.preset), name }));
          break;
        case "rename":
          library.accept(
            await renameEqPreset({ preset: eqKey(dialog.preset), name }),
          );
          break;
        case "delete": {
          await deleteEqPreset(eqKey(dialog.preset));
          const other = state.entries.filter(
            ({ preset }) => preset.origin === "custom",
          );
          const index = other.findIndex(
            ({ preset }) => preset.id === dialog.preset.id,
          );
          afterClose.current =
            (other[index + 1] ?? other[index - 1])?.preset.id ?? "";
          library.remove(dialog.preset.id);
          break;
        }
        case "restore":
          library.restore(dialog.id);
          break;
        case "retry":
          await library.retry(dialog.id, dialog.revision);
          break;
        case "switch": {
          const previous = library.get(dialog.id);
          if (!previous) return;
          library.accept(
            await createEqPreset({ name, bands: previous.completed }),
          );
          library.discard(dialog.id);
          show(dialog.next);
          break;
        }
        case "import":
          if (!dialog.preview) return;
          add(await importAstroeq(dialog.preview.text));
          break;
      }
      setDialog(null);
    } catch (reason) {
      if ("preset" in dialog && staleEq(reason)) {
        setFailure(
          "O preset mudou. Feche a janela e recarregue o item antes de tentar novamente.",
        );
        void library.refresh(dialog.preset.id).catch(() => {});
      } else {
        setFailure(errorText(reason));
      }
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (dialog || afterClose.current === null) return;
    const adjacent = afterClose.current;
    afterClose.current = null;
    const item = Array.from(
      customList.current?.querySelectorAll<HTMLElement>("[data-eq-preset]") ??
        [],
    ).find((row) => row.dataset.eqPreset === adjacent);
    (item?.querySelector("button") ?? addButton.current)?.focus();
  }, [dialog]);

  const named =
    dialog && ["new", "rename", "duplicate", "switch"].includes(dialog.kind);
  const editorProps = current && {
    bands: current.draft,
    band: state.band,
    select: (band: number) => library.selectBand(band),
    update: (
      band: number,
      patch: Partial<
        Pick<EqBands[number], "gainDb" | "frequencyHz" | "bandwidthRaw">
      >,
    ) => {
      if (!locked) library.previewBand(current.preset.id, band, patch);
    },
    finish: () => {
      if (!locked) library.finish(current.preset.id);
    },
    cancel: () => library.cancelGesture(current.preset.id),
  };
  // REF-062: só depois de uma carga bem-sucedida (os presets de fábrica sempre
  // vêm nela); carregamento e falha têm avisos próprios.
  const presets = state.entries.filter(({ preset }) => !isSlot(preset.id));
  const noCustom =
    presets.length > 0 &&
    presets.every(({ preset }) => preset.origin === "factory");
  function group(origin: EqPreset["origin"]) {
    return state.entries
      .filter(({ preset }) => preset.origin === origin && !isSlot(preset.id))
      .map(({ preset, completed, saving, error }) => (
        <div key={preset.id} data-eq-preset={preset.id}>
          <PresetMenu
            name={preset.name}
            factory={origin === "factory"}
            disabled={busy || saving}
            selected={id === preset.id}
            previewing={listening && id === preset.id}
            slot={targetSlot}
            onSelect={() => choose(preset.id)}
            onApply={(slot) => {
              if (slots.preview) void session.keepPreview(preset.id);
              else session.applyPreset(slot, completed);
            }}
            onAction={(kind) => void action(kind, preset)}
          />
          {error && (
            <div className="eq-save-problem" role="status">
              <span>
                {t(
                  error === "conflict"
                    ? "O preset mudou. Seu rascunho foi preservado."
                    : "Falha ao salvar. Seu rascunho foi preservado.",
                )}
              </span>
              <Button
                type="button"
                disabled={saving || busy}
                onClick={() =>
                  error === "conflict"
                    ? void prepareConflict(preset.id)
                    : void library.retry(preset.id)
                }
              >
                {t(
                  error === "conflict"
                    ? "Aplicar rascunho"
                    : "Tentar novamente",
                )}
              </Button>
            </div>
          )}
        </div>
      ));
  }

  return (
    <div className="eq-page">
      {device?.model === "astro_a50_gen4_pc_xbox" ? (
        <AstroWatched key={`${device.id}:${device.generation}`} device={device}>
          {(snapshot) => (
            <>
              <DeviceHeader heading={heading} title="Equalizador">
                <AstroHeaderStatus device={device} snapshot={snapshot} />
              </DeviceHeader>
              {snapshot?.defaultPlayback === "chat_playback" && (
                <ChannelNotice />
              )}
            </>
          )}
        </AstroWatched>
      ) : (
        <DeviceHeader heading={heading} title="Equalizador" />
      )}
      <div className="eq-columns">
        <section
          className="eq-panel eq-editor"
          aria-label={t("Editor do equalizador")}
          onPointerDownCapture={(event) =>
            adjusting.current.pointers.add(event.pointerId)
          }
          onKeyDownCapture={(event) => {
            // Num campo de texto, essas teclas só movem o cursor.
            if (rangeKeys.has(event.key) && !editsText(event.target as Element))
              adjusting.current.keys.add(event.key);
          }}
          onKeyUpCapture={(event) => adjusting.current.keys.delete(event.key)}
          onBlurCapture={() => adjusting.current.keys.clear()}
        >
          <div className="eq-toolbar">
            <div className="eq-title">
              <h2
                className="text-section font-semibold"
                data-tooltip={current?.preset.name}
              >
                {current
                  ? current.preset.name.trim() || t("Sem nome")
                  : t("Equalizador")}
              </h2>
              <span className="eq-preview-state" role="status">
                {current &&
                  !slotOpen &&
                  !connecting &&
                  (listening ||
                    (access === "unread"
                      ? lateMemory
                      : access !== "ready")) && (
                    <>
                      {listening ? (
                        <AudioLines
                          size={16}
                          aria-hidden
                          className="eq-preview-icon"
                        />
                      ) : (
                        <Info size={16} aria-hidden />
                      )}
                      {t(
                        listening
                          ? "Em prévia"
                          : access === "unread"
                            ? "Lendo a memória…"
                            : "Prévia indisponível",
                      )}
                    </>
                  )}
              </span>
            </div>
            <div className="eq-toolbar-actions">
              {/* REF-028: o espaço do Desfazer fica reservado à esquerda do
                  Restaurar, para a barra não se mover quando ele aparece. */}
              <span className="eq-undo-slot">
                {current && canUndo(current) && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    className="eq-tool"
                    disabled={locked}
                    aria-label={t("Desfazer")}
                    aria-keyshortcuts="Control+Z"
                    data-tooltip={t("Desfazer")}
                    onClick={() => library.undo(current.preset.id)}
                  >
                    <Undo2 size={20} aria-hidden />
                  </Button>
                )}
              </span>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="eq-tool"
                data-tooltip={t("Restaurar parâmetros do preset")}
                aria-label={t("Restaurar parâmetros do preset")}
                disabled={
                  !current ||
                  locked ||
                  sameBands(current.completed, current.baseline)
                }
                onClick={() => {
                  if (!current) return;
                  if (current.preset.origin === "custom")
                    open({ kind: "restore", id: current.preset.id });
                  else library.restore(current.preset.id);
                }}
              >
                <RotateCcw size={20} aria-hidden />
              </Button>
              <div
                className="eq-modes"
                role="group"
                aria-label={t("Modo do equalizador")}
              >
                {(["basic", "advanced"] as const).map((mode) => (
                  <button
                    type="button"
                    key={mode}
                    aria-pressed={state.mode === mode}
                    onClick={() => library.setMode(mode)}
                  >
                    {t(mode === "basic" ? "Básico" : "Avançado")}
                  </button>
                ))}
              </div>
            </div>
          </div>
          {id && editorProps && (
            <div className="eq-editor-body" inert={locked}>
              {state.mode === "basic" ? (
                <BasicEditor key={id} {...editorProps} />
              ) : (
                <AdvancedEditor key={id} {...editorProps} />
              )}
            </div>
          )}
          {latePresets && <p role="status">{t("Carregando presets…")}</p>}
          {state.loadError && (
            <div role="alert">
              {t("Não foi possível carregar os presets.")}{" "}
              <Button type="button" onClick={() => void library.load()}>
                {t("Tentar novamente")}
              </Button>
            </div>
          )}
        </section>
        <aside className="eq-panel eq-library" aria-label={t("Presets")}>
          <div className="eq-toolbar">
            <h2 className="text-section font-semibold">{t("Presets")}</h2>
            <Button
              type="button"
              size="icon"
              className="eq-tool eq-library-action"
              disabled={busy}
              data-tooltip={t("Importar .astroeq")}
              aria-label={t("Importar .astroeq")}
              onClick={() => open({ kind: "import", preview: null })}
            >
              <FileInput size={20} strokeWidth={1.5} aria-hidden />
            </Button>
          </div>
          {failure && !dialog && (
            <p role="alert" className="text-error">
              {t(failure)}
            </p>
          )}
          <div className="eq-library-group">
            <h3 className="eq-caption">{t("De fábrica")}</h3>
            <div className="eq-preset-list">{group("factory")}</div>
          </div>
          <div className="eq-library-group">
            <div className="eq-toolbar">
              <h3 className="eq-caption">{t("Meus presets")}</h3>
              <Button
                ref={addButton}
                type="button"
                size="icon"
                className="eq-tool eq-library-action"
                disabled={!current || busy}
                data-tooltip={t("Novo preset")}
                aria-label={t("Novo preset")}
                onClick={() => {
                  if (current) open({ kind: "new", bands: current.completed });
                }}
              >
                <Plus size={20} strokeWidth={1.5} aria-hidden />
              </Button>
            </div>
            <div ref={customList} className="eq-preset-list eq-custom-list">
              {group("custom")}
              {noCustom && (
                <p className="eq-custom-empty">
                  {t("Nenhum preset personalizado")}
                </p>
              )}
            </div>
          </div>
        </aside>
      </div>
      <SlotMemory
        key={connection}
        session={session}
        device={device}
        demo={demo}
        active={active}
        selected={slotOpen ? Number(id.slice(id.lastIndexOf(":") + 1)) : null}
        onSelect={choose}
      />
      {dialog && (
        <SettingsDialog
          label={dialogLabels[dialog.kind]}
          className="eq-dialog"
          busy={busy}
          onClose={() => setDialog(null)}
        >
          <form
            className="eq-dialog-form"
            onSubmit={(event) => {
              event.preventDefault();
              void submit();
            }}
          >
            {dialog.kind !== "delete" && (
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="eq-dismiss"
                aria-label={t("Fechar")}
                disabled={busy}
                onClick={() => setDialog(null)}
              >
                <X size={18} aria-hidden />
              </Button>
            )}
            {named && (
              <label>
                {t("Nome do preset")}
                <input
                  data-autofocus
                  className="settings-association-select"
                  value={name}
                  maxLength={4096}
                  disabled={busy}
                  onChange={(event) => setName(event.currentTarget.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" && event.nativeEvent.isComposing)
                      event.preventDefault();
                  }}
                />
              </label>
            )}
            {dialog.kind === "delete" && (
              <p>
                {t("Deseja excluir")} ‘{dialog.preset.name}’?
              </p>
            )}
            {dialog.kind === "restore" && (
              <p>
                {t(
                  "Restaurar as bandas do snapshot carregado ao iniciar a edição?",
                )}
              </p>
            )}
            {dialog.kind === "retry" && (
              <p>
                {t("Substituir as bandas da revisão")} {dialog.revision}{" "}
                {t("pelos valores do seu rascunho?")}
              </p>
            )}
            {dialog.kind === "switch" && (
              <p>
                {t(
                  "Salve uma cópia, guarde o rascunho nesta sessão ou descarte a edição.",
                )}
              </p>
            )}
            {dialog.kind === "import" && (
              <p className="eq-import-format">
                <FileInput size={18} aria-hidden />
                {dialog.preview?.draft.name ?? t("Preset do ASTRO (.astroeq)")}
              </p>
            )}
            {dialog.kind === "import" && dialog.preview && (
              <div className="eq-import-preview">
                <p>
                  {t(
                    "Estrutura compatível. A origem Gen 4 e a interoperabilidade com o Command Center ainda não foram confirmadas.",
                  )}
                </p>
                <ul>
                  {dialog.preview.draft.bands.map((band) => (
                    <li key={band.index}>
                      {t("Banda")} {band.index} · {band.frequencyHz} Hz ·{" "}
                      {band.gainDb} dB
                      {band.kind === "peaking" &&
                        ` · ${(band.bandwidthRaw / 4096).toFixed(2)}`}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {failure && (
              <p role="alert" className="text-error">
                {t(failure)}
              </p>
            )}
            <div className="settings-dialog-actions">
              {dialog.kind === "switch" && (
                <>
                  <Button
                    type="button"
                    disabled={busy}
                    onClick={() => {
                      show(dialog.next);
                      setDialog(null);
                    }}
                  >
                    {t("Guardar rascunho")}
                  </Button>
                  <Button
                    type="button"
                    disabled={busy}
                    onClick={() => {
                      library.discard(dialog.id);
                      show(dialog.next);
                      setDialog(null);
                    }}
                  >
                    {t("Descartar")}
                  </Button>
                </>
              )}
              <Button
                type="button"
                disabled={busy}
                onClick={() => setDialog(null)}
              >
                {t("Cancelar")}
              </Button>
              {dialog.kind === "import" && !dialog.preview ? (
                <Button
                  type="button"
                  variant="primary"
                  disabled={busy}
                  onClick={() => void loadFile()}
                >
                  {t("Selecionar arquivo")}
                </Button>
              ) : (
                <Button
                  type="submit"
                  variant={dialog.kind === "delete" ? "destructive" : "primary"}
                  disabled={busy || (Boolean(named) && !name.trim())}
                >
                  {t(
                    dialog.kind === "delete"
                      ? "Excluir"
                      : dialog.kind === "switch"
                        ? "Salvar cópia"
                        : dialog.kind === "new"
                          ? "Criar preset"
                          : dialog.kind === "import"
                            ? "Importar"
                            : "Confirmar",
                  )}
                </Button>
              )}
            </div>
          </form>
        </SettingsDialog>
      )}
    </div>
  );
}
