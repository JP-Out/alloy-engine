import { useId, type RefObject } from "react";
import type {
  DeviceSnapshot,
  GlobalSettings,
  KeyboardFormat,
  KeyboardLayout,
  KeyboardPreference,
  LocalDevicePreference,
} from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { AstroCard } from "../astro/controls";
import { DeviceInformation } from "../astro/page";
import { deviceVisuals } from "../home/device-card";
import { Choice } from "../settings/controls";
import { DeviceName, IdentityRequired } from "../settings/device-name";
import { choices } from "../settings/options";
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
  onRename: (name: string | null) => Promise<boolean>;
  onKeyboard: (keyboard: KeyboardPreference) => Promise<boolean>;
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
  onRename,
  onKeyboard,
}: VataSettingsProps) {
  const t = useText();
  // Só a identidade: Configurações nunca pede a leitura da iluminação.
  const identity =
    useVataState(device.id, device.generation, true, false).state?.identity ??
    null;
  const modeId = useId();
  const layoutId = useId();
  const formatId = useId();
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
  const allowed = device.persistentIdentity;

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
    <div className="vata-page vata-settings">
      <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
        {t("Configurações")}
      </h1>
      <header className="vata-device">
        <img
          src={deviceVisuals.redragon_vata_pro_abnt2.source}
          width={418}
          height={166}
          alt=""
        />
        <DeviceName
          editable={allowed}
          original={originalName}
          custom={preferences?.customName}
          busy={preferencesBusy}
          error={preferencesError}
          onSave={onRename}
        />
        {!allowed && <IdentityRequired className="astro-capability" />}
      </header>
      <div className="astro-grid vata-settings-grid">
        <AstroCard title="Identificação">
          <DeviceInformation>
            {identificationRows(device, identity).map((row) => (
              <Row key={row.title} title={row.title} value={row.value} />
            ))}
          </DeviceInformation>
          <p className="astro-capability">{t(identitySummary(identity))}</p>
        </AstroCard>
        <AstroCard title="Preferências">
          {allowed && (
            <div className="astro-row">
              <label htmlFor={modeId} id={`${modeId}-label`}>
                {t("Representação do teclado")}
              </label>
              <Choice
                id={modeId}
                labelId={`${modeId}-label`}
                value={preference.mode}
                options={modes}
                busy={preferencesBusy}
                onChange={choose}
              />
            </div>
          )}
          {allowed && custom ? (
            <>
              <div className="astro-row">
                <label htmlFor={layoutId} id={`${layoutId}-label`}>
                  {t("Layout")}
                </label>
                <Choice
                  id={layoutId}
                  labelId={`${layoutId}-label`}
                  value={effective.layout}
                  options={layouts}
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
                  busy={preferencesBusy}
                  onChange={(format) =>
                    format in choices.keyboardFormat &&
                    pair(effective.layout, format as KeyboardFormat)
                  }
                />
              </div>
            </>
          ) : (
            // Valores herdados (padrão global ou unidade sem identidade
            // persistente) aparecem como informação, não como seletores travados.
            <>
              <DeviceInformation>
                {!allowed && (
                  <Row
                    title="Representação do teclado"
                    value={t(modes[preference.mode])}
                  />
                )}
                <Row
                  title="Layout"
                  value={t(choices.keyboardLayout[effective.layout])}
                />
                <Row
                  title="Formato"
                  value={t(choices.keyboardFormat[effective.format])}
                />
              </DeviceInformation>
              {allowed && (
                <p className="astro-capability">
                  {t("Layout e formato seguem o padrão global.")}
                </p>
              )}
            </>
          )}
          {view.limited && (
            <p role="status" className="astro-capability">
              {t(
                "A prévia ainda não desenha o par escolhido e usa ABNT2 Full Size.",
              )}
            </p>
          )}
          <p className="astro-capability">
            {t(
              "Define só o desenho da prévia. Não altera o teclado, o layout do sistema nem as configurações do firmware.",
            )}
          </p>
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
