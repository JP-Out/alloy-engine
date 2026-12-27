import { useId, type RefObject } from "react";
import type {
  DeviceSnapshot,
  GlobalSettings,
  KeyboardFormat,
  KeyboardLayout,
  KeyboardPreference,
  LocalDevicePreference,
} from "../../lib/contracts";
import type { Personalization } from "../../lib/ipc";
import { useText, type Text } from "../../lib/i18n";
import { AstroCard } from "../astro/controls";
import { DeviceInformation } from "../astro/page";
import { Choice, Switch } from "../settings/controls";
import { DeviceSettingsTop } from "../settings/device-name";
import { choices } from "../settings/options";
import { personalizable } from "../settings/preferences";
import { WaitNotice } from "../../lib/wait";
import { useVataState } from "./client";
import {
  detectedKeyboard,
  identificationRows,
  identitySummary,
  keyboardView,
  supportedKeyboards,
} from "./model";

const modes = {
  global: "Usar padrão global",
  custom: "Personalizar",
} as const satisfies Record<KeyboardPreference["mode"], Text>;

export interface VataSettingsProps {
  device: DeviceSnapshot;
  heading: RefObject<HTMLHeadingElement | null>;
  originalName: string;
  preferences?: LocalDevicePreference;
  global?: GlobalSettings;
  preferencesBusy: boolean;
  preferencesError: Text | null;
  onPersonalize: (next: Personalization) => Promise<boolean>;
  onKeyboard: (keyboard: KeyboardPreference) => Promise<boolean>;
  onHighlightKeys: (enabled: boolean) => Promise<boolean>;
}

function Row({ title, value }: { title: Text; value: string | null }) {
  const t = useText();
  return (
    <div className="astro-row">
      <dt>{t(title)}</dt>
      <dd>{value ?? t("Indisponível")}</dd>
    </div>
  );
}

/**
 * Configurações do VATA PRO: identificação e representação do teclado. Só mostra
 * dados com fonte confiável: ID, revisão e porta USB observados no udev/sysfs
 * (a porta só quando inequívoca); série e firmware ficam de fora.
 */
export function VataSettings({
  device,
  heading,
  originalName,
  preferences,
  global,
  preferencesBusy,
  preferencesError,
  onPersonalize,
  onKeyboard,
  onHighlightKeys,
}: VataSettingsProps) {
  const t = useText();
  // Só a identidade: Configurações nunca pede a leitura da iluminação.
  const { state, first } = useVataState(
    device.id,
    device.generation,
    true,
    false,
  );
  const identity = state?.identity ?? null;
  const summary = identitySummary(identity);
  const modeId = useId();
  const layoutId = useId();
  const formatId = useId();
  const highlightId = useId();
  const preference: KeyboardPreference = preferences?.keyboard ?? {
    mode: "global",
  };
  const view = keyboardView(preference, global ?? null, detectedKeyboard);
  const effective = view.requested;
  const layouts = Object.fromEntries(
    Object.entries(choices.keyboardLayout).filter(([layout]) =>
      supportedKeyboards.some((pair) => pair.layout === layout),
    ),
  ) as Record<string, Text>;
  const formats = Object.fromEntries(
    Object.entries(choices.keyboardFormat).filter(([format]) =>
      supportedKeyboards.some((pair) => pair.format === format),
    ),
  ) as Record<string, Text>;
  const custom = preference.mode === "custom";
  const allowed = personalizable(device, preferences);

  function choose(mode: string) {
    if (mode === "global") void onKeyboard({ mode: "global" });
    else if (mode === "custom") {
      void onKeyboard({
        mode: "custom",
        layout: effective.layout,
        format: effective.format,
      });
    }
  }

  function pair(layout: KeyboardLayout, format: KeyboardFormat) {
    void onKeyboard({ mode: "custom", layout, format });
  }

  return (
    <div className="vata-page vata-settings device-settings">
      <WaitNotice waiting={first} corner />
      <DeviceSettingsTop
        heading={heading}
        model="redragon_vata_pro_abnt2"
        editable={allowed}
        original={originalName}
        preferences={preferences}
        busy={preferencesBusy}
        error={preferencesError}
        onSave={onPersonalize}
      />
      <div className="astro-grid vata-settings-grid">
        <AstroCard title="Identificação">
          <DeviceInformation>
            {identificationRows(device, identity).map((row) => (
              <Row
                key={row.title}
                title={row.title}
                value={row.value ?? (first ? "—" : null)}
              />
            ))}
          </DeviceInformation>
          {summary && <p className="astro-capability">{t(summary)}</p>}
        </AstroCard>
        <AstroCard title="Preferências">
          {/* Sempre seletores: bloqueados mostram o valor efetivo. A
              representação exige identidade persistente; layout e formato
              só se liberam em "Personalizar". */}
          <div className="astro-row">
            <label htmlFor={modeId} id={`${modeId}-label`}>
              {t("Representação do teclado")}
            </label>
            <Choice
              id={modeId}
              labelId={`${modeId}-label`}
              value={preference.mode}
              options={modes}
              disabled={!allowed}
              busy={preferencesBusy}
              onChange={choose}
            />
          </div>
          <div className="astro-row">
            <label htmlFor={layoutId} id={`${layoutId}-label`}>
              {t("Layout")}
            </label>
            <Choice
              id={layoutId}
              labelId={`${layoutId}-label`}
              value={effective.layout}
              options={layouts}
              disabled={!allowed || !custom}
              busy={preferencesBusy}
              onChange={(layout) =>
                layout in choices.keyboardLayout &&
                pair(layout as KeyboardLayout, effective.format)
              }
            />
          </div>
          <div className="astro-row">
            <label htmlFor={formatId} id={`${formatId}-label`}>
              {t("Formato")}
            </label>
            <Choice
              id={formatId}
              labelId={`${formatId}-label`}
              value={effective.format}
              options={formats}
              disabled={!allowed || !custom}
              busy={preferencesBusy}
              onChange={(format) =>
                format in choices.keyboardFormat &&
                pair(effective.layout, format as KeyboardFormat)
              }
            />
          </div>
          {view.limited && (
            <p role="status" className="astro-capability">
              {`${t("Combinação indisponível. A prévia usa")} ${view.name}.`}
            </p>
          )}
          <div className="astro-row">
            <label htmlFor={highlightId}>
              {t("Destacar teclas pressionadas")}
            </label>
            <Switch
              id={highlightId}
              describedBy={undefined}
              checked={preferences?.highlightKeys ?? false}
              disabled={!allowed}
              busy={preferencesBusy}
              onChange={(enabled) => void onHighlightKeys(enabled)}
            />
          </div>
          {allowed && preferencesError && (
            <p role="alert" className="astro-capability">
              {t(preferencesError)}
            </p>
          )}
        </AstroCard>
      </div>
    </div>
  );
}
