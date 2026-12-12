import { useId, useState, type RefObject } from "react";
import {
  ABNT2_FULL_SIZE,
  VATA_EFFECTS,
  VATA_LEVEL_MAX,
  type DeviceSnapshot,
  type FieldKind,
  type GlobalSettings,
  type LocalDevicePreference,
} from "../../lib/contracts";
import { useText } from "../../lib/i18n";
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
import { useDemoDraft } from "./demo-store";
import {
  clampLevel,
  clampPalette,
  detectedKeyboard,
  effectiveKeyboard,
  emissionFor,
  fieldsFor,
  keyboardName,
  paletteChoices,
  selectEffect,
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
 * Iluminação do VATA PRO. Em demonstração, os controles editam um rascunho
 * local. Sem dados reais, mostra a estrutura indisponível: não há leitura do
 * teclado nesta versão e nenhuma operação física é simulada como bem-sucedida.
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
  const [draft, update] = useDemoDraft(device.id);
  const [editingColor, setEditingColor] = useState(false);
  const connected = device.connection === "connected";
  const available = demo && connected;
  const locked = !available || !draft.on;
  const fields = fieldsFor(draft.mode);
  const effect = fields.kind === "known" ? fields.effect : null;
  const field = (kind: FieldKind) =>
    effect?.fields.find((candidate) => candidate.kind === kind) ?? null;
  const emission = available
    ? emissionFor(draft)
    : { kind: "unavailable" as const };
  const keyboard = effectiveKeyboard(
    preferences?.keyboard,
    global ?? null,
    detectedKeyboard,
  );
  const layoutName = keyboardName(keyboard.layout, keyboard.format);
  const direction = field("direction");
  const color = field("color");
  const palette = field("palette");

  return (
    <div className="vata-page">
      <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
        {t("Iluminação")}
      </h1>
      <section className="vata-identity" aria-label={PRODUCT_NAME}>
        <p className="vata-product">{PRODUCT_NAME}</p>
        <KeyboardPreview
          geometry={ABNT2_FULL_SIZE}
          emission={emission}
          layoutName={layoutName}
        />
      </section>
      {!connected && (
        <p role="status" className="astro-feedback">
          {t("Dispositivo indisponível.")}
        </p>
      )}
      {connected && !demo && (
        <p role="status" className="astro-feedback">
          {t("Leitura da iluminação ainda não disponível nesta versão.")}
        </p>
      )}
      <section className="vata-controls" aria-labelledby={ids.title}>
        <div className="vata-controls-head">
          <h2 id={ids.title} className="text-section font-semibold">
            {t("Iluminação")}
          </h2>
          {available ? (
            <Switch
              id={`${ids.title}-switch`}
              describedBy={undefined}
              labelledBy={ids.title}
              checked={draft.on}
              onChange={(on) => update((previous) => ({ ...previous, on }))}
            />
          ) : (
            <span className="vata-toggle-unavailable">
              <span>{t("Desligamento em validação")}</span>
              <Switch
                id={`${ids.title}-switch`}
                describedBy={undefined}
                labelledBy={ids.title}
                checked={false}
                disabled
                onChange={() => undefined}
              />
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
              disabled={locked}
              labelId={ids.effect}
              onSelect={(mode) =>
                update((previous) => selectEffect(previous, mode))
              }
            />
          </div>
          {available && field("brightness") && (
            <SteppedSlider
              label="Brilho"
              value={draft.brightness}
              max={VATA_LEVEL_MAX}
              disabled={locked}
              onChange={(value) =>
                update((previous) => ({
                  ...previous,
                  brightness: clampLevel(value),
                }))
              }
            />
          )}
          {available && field("speed") && (
            <SteppedSlider
              label="Velocidade"
              value={draft.speed}
              max={VATA_LEVEL_MAX}
              disabled={locked}
              onChange={(value) =>
                update((previous) => ({
                  ...previous,
                  speed: clampLevel(value),
                }))
              }
            />
          )}
          {available && direction?.domain.kind === "direction" && (
            <div className="vata-field">
              <FieldLabel id={ids.direction} text="Direção" />
              <DirectionControl
                set={direction.domain.set}
                value={draft.direction}
                disabled={locked}
                labelId={ids.direction}
                onChange={(value) =>
                  update((previous) => ({ ...previous, direction: value }))
                }
              />
              <Note>{t("Sentido físico em validação")}</Note>
            </div>
          )}
          {available && color?.compatibility === "compatible" && (
            <div className="vata-field">
              <FieldLabel id={ids.color} text="Cor das teclas" />
              <ColorField
                color={draft.color}
                disabled={locked}
                labelId={ids.color}
                onOpen={() => setEditingColor(true)}
              />
            </div>
          )}
          {available && palette && (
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
          {available && effect?.perKeyEditor && (
            <div className="vata-field">
              <FieldLabel id={ids.custom} text="Iluminação por tecla" />
              <Note>{t("Editor indisponível")}</Note>
            </div>
          )}
          {available && color?.compatibility === "conditional" && (
            <p className="vata-note vata-wide">
              {t("Cor em validação para este efeito.")}
            </p>
          )}
        </div>
      </section>
      {editingColor && (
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
