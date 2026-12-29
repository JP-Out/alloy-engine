import { Unplug } from "lucide-react";
import { useId, useRef, useState, type ReactNode, type RefObject } from "react";
import {
  VATA_EFFECTS,
  VATA_SAMPLE_KEYS,
  type DeviceSnapshot,
  type GlobalSettings,
  type LocalDevicePreference,
} from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { PageMotion, WaitNotice } from "../../lib/wait";
import { UsbIcon } from "../../components/icons/usb";
import { DeviceHeader, DeviceHeaderItem } from "../navigation/device-header";
import { deviceStatus } from "../device-status";
import { DeviceTitle } from "../navigation/device-title";
import { Switch } from "../settings/controls";
import {
  ColorEditor,
  ColorField,
  DirectionControl,
  EffectPicker,
  FieldLabel,
  Note,
  PaletteControl,
  SteppedSlider,
} from "./controls";
import { useVataState } from "./client";
import { useDemoDraft } from "./demo-store";
import { KeyBar, KeyColorField, useKeyEditor } from "./key-editor";
import {
  clampLevel,
  clampPalette,
  detectedKeyboard,
  fieldsFor,
  levelsFor,
  keyboardView,
  lightingView,
  readStatus,
  readingView,
  selectEffect,
  toggleLighting,
  waitingShows,
  withBrightness,
  writeStatus,
  writeView,
} from "./model";
import { KeyboardPreview } from "./preview";

export interface VataProps {
  device: DeviceSnapshot;
  heading: RefObject<HTMLHeadingElement | null>;
  /** Dados de demonstração (simulação do canal Dev). Sem eles, não há dado do teclado. */
  demo: boolean;
  /** A tela está visível, sem as Configurações por cima. */
  active: boolean;
  reducedMotion?: boolean;
  preferences?: LocalDevicePreference;
  global?: GlobalSettings;
}

/**
 * Iluminação do VATA PRO. Em demonstração (Dev simulado), os controles editam
 * um rascunho local. No inventário real, mostra a leitura confirmada do
 * teclado; sem leitura válida, a estrutura fica indisponível e nenhum valor é
 * inventado. Com a capacidade de escrita (07.5), só os controles liberados
 * para o efeito lido enviam uma intenção por gesto concluído; os demais
 * continuam somente leitura.
 */
export function VataLighting({
  device,
  heading,
  demo,
  active,
  reducedMotion = false,
  preferences,
  global,
}: VataProps) {
  const t = useText();
  const ids = {
    title: useId(),
    effect: useId(),
    direction: useId(),
    color: useId(),
    palette: useId(),
    custom: useId(),
  };
  const [demoDraft, update] = useDemoDraft(device.id);
  const [editingColor, setEditingColor] = useState(false);
  const connected = device.connection === "connected";
  const physical = useVataState(device.id, device.generation, !demo, true);
  const read = physical.state?.read;
  const reading =
    !demo && connected && read?.kind === "confirmed"
      ? readingView(read.snapshot)
      : null;
  // À espera da primeira leitura: a forma do painel, sem valor algum.
  const first = connected && physical.first;
  const { rereading } = physical;
  const status =
    demo || !connected || first ? null : readStatus(physical.state);
  // Só sobre uma leitura confirmada da unidade real (ou da simulação rotulada).
  const write = writeView(reading ? physical.state : null);
  const pending = write.pending;
  const paused = write.dark || rereading;
  // Só o que a releitura travou fica sem se apagar; o resto já estava assim.
  const waits = (allowed: boolean) =>
    (rereading && allowed && !write.dark) || undefined;
  const written = demo || !connected ? null : writeStatus(physical.state);
  const pendingLevel = (kind: "brightness" | "speed") =>
    pending?.kind === kind ? pending.value : null;
  const draft =
    reading?.draft ??
    (first
      ? { ...demoDraft, mode: physical.lastMode ?? demoDraft.mode }
      : demoDraft);
  const demoView = lightingView(draft, { demo, connected });
  const view = reading
    ? {
        available: true,
        toggle: reading.toggle,
        locked: true,
        emission: reading.emission,
        shows: reading.shows,
      }
    : first
      ? {
          ...demoView,
          shows: waitingShows(draft, physical.lastMode !== undefined),
        }
      : demoView;
  const { available, locked, shows } = view;
  // Escala do controle: os níveis liberados agora ou, sem acesso (só leitura,
  // alteração pendente), os do catálogo para o efeito.
  const scale = (kind: "brightness" | "speed") =>
    write[kind].length > 0 ? write[kind] : levelsFor(draft.mode, kind);
  const fields = fieldsFor(draft.mode);
  const direction =
    fields.kind === "known"
      ? fields.effect.fields.find((field) => field.kind === "direction")
      : undefined;
  const keyboard = keyboardView(
    preferences?.keyboard,
    global ?? null,
    detectedKeyboard,
  );
  // Cor por tecla (REF-082): as escolhas ficam só na prévia até o botão gravar.
  const last = physical.state?.write.last;
  const keysResult = last?.intent.kind === "keys" ? last.kind : null;
  const editor = useKeyEditor({
    id: device.id,
    geometry: keyboard.geometry,
    read: demo
      ? connected && shows.perKeyEditor
        ? VATA_SAMPLE_KEYS
        : null
      : (reading?.keys ?? null),
    rereading,
    original: demo
      ? VATA_SAMPLE_KEYS
      : (physical.state?.write.originalKeys ?? null),
    unconfirmed: keysResult === "unconfirmed",
    listening: active,
  });
  const keysLocked = reading ? !write.keys || write.dark : locked;
  const picking =
    editor.draft && (demo || physical.state?.write.enabled)
      ? {
          ids: editor.selected,
          target: editor.preview,
          onChange: pending || keysLocked ? undefined : editor.choose,
        }
      : null;

  const root = useRef<HTMLDivElement>(null);

  return (
    <div ref={root} className="vata-page">
      <PageMotion
        root={root}
        waiting={first}
        notices={`${connected}|${status?.text}`}
      />
      <DeviceHeader heading={heading} title="Iluminação">
        <WaitNotice waiting={first || rereading} />
        <DeviceHeaderItem>
          {connected ? (
            <UsbIcon size={16} aria-hidden />
          ) : (
            <Unplug size={16} aria-hidden />
          )}
          {t(deviceStatus(device.connection, null, false, false))}
        </DeviceHeaderItem>
      </DeviceHeader>
      <section className="vata-identity" aria-label={device.displayName}>
        <DeviceTitle device={device} className="vata-product" />
        <KeyboardPreview
          geometry={keyboard.geometry}
          emission={
            view.emission.kind === "keys" && editor.draft
              ? { ...view.emission, colors: editor.draft.colors }
              : view.emission
          }
          selection={picking}
          reading={first}
          fullSize={first && shows.perKeyEditor}
          animate={!reducedMotion && (global?.animateRgb ?? true)}
          active={active}
          rate={global?.previewRate}
          layoutName={keyboard.name}
          highlight={
            active && connected && (preferences?.highlightKeys ?? false)
          }
        />
      </section>
      {!connected && (
        <p role="status" className="astro-feedback">
          {t("Dispositivo indisponível.")}
        </p>
      )}
      {status && (
        <div className="astro-safety astro-feedback">
          <p role="status">
            {t(status.text)}
            {status.notSent && ` ${t("Nada foi enviado.")}`}
          </p>
          {status.retry && (
            <button
              type="button"
              className="astro-choice alloy-button"
              onClick={physical.refresh}
            >
              {t("Ler novamente")}
            </button>
          )}
        </div>
      )}
      <section className="vata-controls" aria-labelledby={ids.title}>
        <div
          className="vata-controls-head"
          data-rereading={(rereading && !!write.toggle) || undefined}
        >
          <h2 id={ids.title} className="text-section font-semibold">
            {t("Iluminação")}
          </h2>
          {available && view.toggle !== "unknown" ? (
            <Switch
              id={`${ids.title}-switch`}
              describedBy={undefined}
              labelledBy={ids.title}
              checked={
                pending?.kind === "lighting" ? pending.on : view.toggle === "on"
              }
              disabled={!!reading && (!write.toggle || rereading)}
              onChange={() =>
                reading
                  ? write.toggle && physical.apply(write.toggle)
                  : update(toggleLighting)
              }
            />
          ) : (
            <span className="vata-toggle-unavailable" role="status">
              {first ? "—" : t(reading ? "Em validação" : "Sem leitura")}
            </span>
          )}
        </div>
        <hr />
        <div
          className="vata-grid"
          data-locked={
            first ? false : reading ? !write.enabled || write.dark : locked
          }
        >
          <div className="vata-field" data-rereading={waits(!!write.effects)}>
            <FieldLabel id={ids.effect} text="Efeito" />
            <EffectPicker
              effects={
                reading && write.effects
                  ? VATA_EFFECTS.filter(
                      (effect) =>
                        write.effects?.includes(effect.id) ||
                        effect.id === draft.mode,
                    )
                  : VATA_EFFECTS
              }
              mode={
                pending?.kind === "effect"
                  ? pending.id
                  : available
                    ? draft.mode
                    : null
              }
              placeholder={first ? "—" : t("Indisponível")}
              disabled={reading ? !write.effects || paused : locked}
              labelId={ids.effect}
              onSelect={(mode) =>
                reading
                  ? mode !== draft.mode &&
                    physical.apply({ kind: "effect", id: mode })
                  : update((previous) => selectEffect(previous, mode))
              }
            />
          </div>
          {reading?.raw.brightness != null && (
            <RawField label="Brilho" raw={reading.raw.brightness} />
          )}
          {shows.brightness && (
            <Unconfirmed when={!!reading?.unconfirmed.brightness}>
              {reading ? (
                <SteppedSlider
                  label="Brilho"
                  value={
                    pendingLevel("brightness") ??
                    write.restore ??
                    draft.brightness
                  }
                  levels={scale("brightness")}
                  disabled={write.brightness.length === 0 || write.dark}
                  paused={rereading}
                  choosing={write.choosing}
                  onCommit={(value) =>
                    physical.apply({ kind: "brightness", value })
                  }
                />
              ) : (
                <SteppedSlider
                  label="Brilho"
                  value={first ? null : draft.brightness}
                  levels={scale("brightness")}
                  disabled={locked}
                  onChange={(value) =>
                    update((previous) => withBrightness(previous, value))
                  }
                />
              )}
            </Unconfirmed>
          )}
          {reading?.raw.speed != null && (
            <RawField label="Velocidade" raw={reading.raw.speed} />
          )}
          {shows.speed && (
            <Unconfirmed when={!!reading?.unconfirmed.speed}>
              {reading ? (
                <SteppedSlider
                  label="Velocidade"
                  value={pendingLevel("speed") ?? draft.speed}
                  levels={scale("speed")}
                  disabled={write.speed.length === 0 || write.dark}
                  paused={rereading}
                  onCommit={(value) => physical.apply({ kind: "speed", value })}
                />
              ) : (
                <SteppedSlider
                  label="Velocidade"
                  value={first ? null : draft.speed}
                  levels={scale("speed")}
                  disabled={locked}
                  onChange={(value) =>
                    update((previous) => ({
                      ...previous,
                      speed: clampLevel(value),
                    }))
                  }
                />
              )}
            </Unconfirmed>
          )}
          {shows.direction && direction?.domain.kind === "direction" && (
            <div className="vata-field" data-rereading={waits(write.direction)}>
              <FieldLabel id={ids.direction} text="Direção" />
              <DirectionControl
                set={direction.domain.set}
                value={
                  pending?.kind === "direction"
                    ? pending.choice
                    : first || reading?.raw.direction != null
                      ? null
                      : draft.direction
                }
                disabled={reading ? !write.direction || paused : locked}
                labelId={ids.direction}
                onChange={(value) =>
                  reading
                    ? value !== draft.direction &&
                      physical.apply({ kind: "direction", choice: value })
                    : update((previous) => ({ ...previous, direction: value }))
                }
              />
              {reading?.raw.direction != null && (
                <Note>
                  {t("Valor bruto")} 0x
                  {reading.raw.direction.toString(16).padStart(2, "0")}
                </Note>
              )}
            </div>
          )}
          {shows.color && (
            <div className="vata-field" data-rereading={waits(write.color)}>
              <FieldLabel id={ids.color} text="Cor das teclas" />
              <ColorField
                color={
                  first
                    ? null
                    : pending?.kind === "color"
                      ? pending
                      : draft.color
                }
                disabled={reading ? !write.color || paused : locked}
                labelId={ids.color}
                onOpen={() => setEditingColor(true)}
              />
            </div>
          )}
          {shows.palette && (
            <div className="vata-field" data-rereading={waits(write.palette)}>
              <FieldLabel id={ids.palette} text="Paleta predefinida" />
              <PaletteControl
                value={
                  pending?.kind === "palette"
                    ? pending.position
                    : first || reading?.raw.palette != null
                      ? null
                      : draft.palette
                }
                disabled={reading ? !write.palette || paused : locked}
                labelId={ids.palette}
                onChange={(index) =>
                  reading
                    ? index !== draft.palette &&
                      physical.apply({ kind: "palette", position: index })
                    : update((previous) => ({
                        ...previous,
                        palette: clampPalette(index),
                      }))
                }
              />
              {reading?.raw.palette != null && (
                <Note>
                  {t("Valor bruto")} {reading.raw.palette}
                </Note>
              )}
            </div>
          )}
          {shows.perKeyEditor && (editor.draft || first) && (
            <KeyColorField editor={editor} disabled={keysLocked} />
          )}
          {shows.perKeyEditor && !editor.draft && !first && (
            <div className="vata-field">
              <FieldLabel id={ids.custom} text="Iluminação por tecla" />
              <Note>{t("Indisponível")}</Note>
            </div>
          )}
        </div>
        {shows.perKeyEditor &&
          (first
            ? physical.state?.write.enabled !== false
            : editor.draft && (demo || write.enabled)) && (
            <KeyBar
              editor={editor}
              geometry={keyboard.geometry}
              disabled={keysLocked}
              paused={rereading}
              saving={pending?.kind === "keys"}
              saved={keysResult === "confirmed"}
              onSave={(colors) =>
                reading
                  ? physical.apply({ kind: "keys", colors })
                  : editor.settle()
              }
            />
          )}
      </section>
      {written &&
        !(
          read?.kind === "refused" &&
          written.tone === "refused" &&
          written.text === status?.text
        ) && (
          <p role="status" className="vata-note astro-feedback">
            {written.tone === "failed" && (
              <strong>{t("Sem confirmação")}. </strong>
            )}
            {written.tone === "refused" && written.notSent && (
              <strong>{t("Não aplicado")}. </strong>
            )}
            {t(written.text)}
            {written.notSent && ` ${t("Nada foi enviado.")}`}
          </p>
        )}
      {reading && !write.enabled && (
        <p className="vata-note astro-caption">{t("Só leitura")}</p>
      )}
      {editingColor && (!reading || write.color) && (
        <ColorEditor
          applied={draft.color}
          paused={rereading}
          onClose={() => setEditingColor(false)}
          onApply={(next) =>
            reading
              ? physical.apply({ kind: "color", ...next })
              : update((previous) => ({ ...previous, color: next }))
          }
        />
      )}
      {demo && <p className="astro-demo astro-caption">{t("Demonstração")}</p>}
    </div>
  );
}

/** Valor lido fora do domínio documentado: exibido em bruto, sem controle. */
function RawField({ label, raw }: { label: Text; raw: number }) {
  const t = useText();
  const id = useId();
  return (
    <div className="vata-field" role="group" aria-labelledby={id}>
      <span className="vata-field-head">
        <FieldLabel id={id} text={label} />
        <Note>{t("O valor está fora da faixa documentada.")}</Note>
      </span>
      <span>
        {t("Valor bruto")} {raw}
      </span>
    </div>
  );
}

/** Campo lido cuja leitura ainda não foi confirmada para o efeito. */
function Unconfirmed({
  when,
  children,
}: {
  when: boolean;
  children: ReactNode;
}) {
  const t = useText();
  if (!when) return children;
  return (
    <div className="vata-field">
      {children}
      <Note>{t("Em validação")}</Note>
    </div>
  );
}
