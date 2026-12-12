import { useId, useState, type ReactNode, type RefObject } from "react";
import {
  VATA_EFFECTS,
  VATA_LEVEL_MAX,
  type DeviceSnapshot,
  type GlobalSettings,
  type LocalDevicePreference,
} from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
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
import {
  clampLevel,
  clampPalette,
  detectedKeyboard,
  fieldsFor,
  keyboardView,
  lightingView,
  paletteChoices,
  readStatus,
  readingView,
  selectEffect,
  toggleLighting,
  withBrightness,
} from "./model";
import { KeyboardPreview } from "./preview";

export const PRODUCT_NAME = "Redragon VATA PRO";

export interface VataProps {
  device: DeviceSnapshot;
  heading: RefObject<HTMLHeadingElement | null>;
  /** Dados de demonstração (simulação do canal Dev). Sem eles, não há dado do teclado. */
  demo: boolean;
  preferences?: LocalDevicePreference;
  global?: GlobalSettings;
}

/**
 * Iluminação do VATA PRO. Em demonstração (Dev simulado), os controles editam
 * um rascunho local. No inventário real, mostra a leitura confirmada do
 * teclado em controles somente leitura; sem leitura válida, a estrutura fica
 * indisponível e nenhum valor é inventado. Não há escrita física.
 */
export function VataLighting({
  device,
  heading,
  demo,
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
  const status = demo || !connected ? null : readStatus(physical.state);
  const draft = reading?.draft ?? demoDraft;
  const demoView = lightingView(draft, { demo, connected });
  const view = reading
    ? {
        available: true,
        toggle: reading.toggle,
        locked: true,
        emission: reading.emission,
        shows: {
          ...reading.shows,
          colorPending: lightingView(draft, { demo: true, connected: true })
            .shows.colorPending,
        },
      }
    : demoView;
  const { available, locked, shows } = view;
  const ignore = () => {};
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

  return (
    <div className="vata-page">
      <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
        {t("Iluminação")}
      </h1>
      <section className="vata-identity" aria-label={PRODUCT_NAME}>
        <p className="vata-product">{PRODUCT_NAME}</p>
        <KeyboardPreview
          geometry={keyboard.geometry}
          emission={view.emission}
          layoutName={keyboard.name}
        />
      </section>
      {!connected && (
        <p role="status" className="astro-feedback">
          {t("Dispositivo indisponível.")}
        </p>
      )}
      {status && (
        <div className="astro-safety astro-feedback">
          <p role="status">{t(status.text)}</p>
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
        <div className="vata-controls-head">
          <h2 id={ids.title} className="text-section font-semibold">
            {t("Iluminação")}
          </h2>
          {available && view.toggle !== "unknown" ? (
            <Switch
              id={`${ids.title}-switch`}
              describedBy={undefined}
              labelledBy={ids.title}
              checked={view.toggle === "on"}
              disabled={!!reading}
              onChange={() => (reading ? ignore() : update(toggleLighting))}
            />
          ) : (
            <span className="vata-toggle-unavailable" role="status">
              {t("Estado da iluminação desconhecido")}
            </span>
          )}
        </div>
        <hr />
        <div className="vata-grid" data-locked={locked}>
          <div className="vata-field">
            <FieldLabel id={ids.effect} text="Efeito" />
            <EffectPicker
              effects={VATA_EFFECTS}
              mode={available ? draft.mode : null}
              placeholder={t("Indisponível")}
              disabled={locked || !!reading}
              labelId={ids.effect}
              onSelect={(mode) =>
                reading
                  ? ignore()
                  : update((previous) => selectEffect(previous, mode))
              }
            />
          </div>
          {reading?.raw.brightness != null && (
            <RawField label="Brilho" raw={reading.raw.brightness} />
          )}
          {shows.brightness && (
            <Unconfirmed when={!!reading?.unconfirmed.brightness}>
              <SteppedSlider
                label="Brilho"
                value={draft.brightness}
                max={VATA_LEVEL_MAX}
                disabled={locked}
                onChange={(value) =>
                  reading
                    ? ignore()
                    : update((previous) => withBrightness(previous, value))
                }
              />
            </Unconfirmed>
          )}
          {reading?.raw.speed != null && (
            <RawField label="Velocidade" raw={reading.raw.speed} />
          )}
          {shows.speed && (
            <Unconfirmed when={!!reading?.unconfirmed.speed}>
              <SteppedSlider
                label="Velocidade"
                value={draft.speed}
                max={VATA_LEVEL_MAX}
                disabled={locked}
                onChange={(value) =>
                  reading
                    ? ignore()
                    : update((previous) => ({
                        ...previous,
                        speed: clampLevel(value),
                      }))
                }
              />
            </Unconfirmed>
          )}
          {shows.direction && direction?.domain.kind === "direction" && (
            <div className="vata-field">
              <FieldLabel id={ids.direction} text="Direção" />
              <DirectionControl
                set={direction.domain.set}
                value={reading?.raw.direction != null ? null : draft.direction}
                disabled={locked}
                labelId={ids.direction}
                onChange={(value) =>
                  reading
                    ? ignore()
                    : update((previous) => ({ ...previous, direction: value }))
                }
              />
              {reading?.raw.direction != null && (
                <Note>
                  {t("Valor bruto")} 0x
                  {reading.raw.direction.toString(16).padStart(2, "0")}
                </Note>
              )}
              <Note>{t("Sentido físico em validação")}</Note>
            </div>
          )}
          {shows.color && (
            <div className="vata-field">
              <FieldLabel id={ids.color} text="Cor das teclas" />
              <ColorField
                color={draft.color}
                disabled={locked}
                labelId={ids.color}
                onOpen={() => (reading ? ignore() : setEditingColor(true))}
              />
            </div>
          )}
          {shows.palette && (
            <div className="vata-field">
              <span className="vata-field-head">
                <FieldLabel id={ids.palette} text="Paleta predefinida" />
                <Note>{t("Em validação")}</Note>
              </span>
              <PaletteControl
                choices={paletteChoices}
                value={draft.palette}
                disabled={locked}
                labelId={ids.palette}
                onChange={(index) =>
                  update((previous) => ({
                    ...previous,
                    palette: clampPalette(index),
                  }))
                }
              />
            </div>
          )}
          {shows.perKeyEditor && (
            <div className="vata-field">
              <FieldLabel id={ids.custom} text="Iluminação por tecla" />
              <Note>{t("Editor indisponível")}</Note>
            </div>
          )}
          {shows.colorPending && (
            <p className="vata-note vata-wide">
              {t("Cor em validação para este efeito.")}
            </p>
          )}
        </div>
      </section>
      {reading && (
        <p className="vata-note astro-caption">
          {t(
            "Somente leitura nesta versão. A alteração da iluminação ainda não está disponível.",
          )}{" "}
          {t(
            "Prévia calculada a partir da leitura. Não reproduz a animação nem o estado instantâneo do teclado.",
          )}
        </p>
      )}
      {editingColor && !reading && (
        <ColorEditor
          applied={draft.color}
          onClose={() => setEditingColor(false)}
          onApply={(next) =>
            update((previous) => ({ ...previous, color: next }))
          }
        />
      )}
      {demo && (
        <p className="astro-demo astro-caption">{t("Dados de demonstração")}</p>
      )}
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
        <Note>{t("Fora do domínio documentado")}</Note>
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
      <Note>{t("Leitura em validação")}</Note>
    </div>
  );
}
