import { Pencil } from "lucide-react";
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
import { DeviceName } from "../settings/device-name";
import { choices } from "../settings/options";
import { detectedKeyboard, effectiveKeyboard } from "./model";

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

function Row({ title, children }: { title: Text; children: string }) {
  const t = useText();
  return (
    <div className="astro-row">
      <dt>{t(title)}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/**
 * Configurações do VATA PRO: identificação e representação do teclado. Só mostra
 * dados com fonte confiável; porta USB, série e firmware ficam de fora.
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
  const modeId = useId();
  const layoutId = useId();
  const formatId = useId();
  const preference: KeyboardPreference = preferences?.keyboard ?? {
    mode: "global",
  };
  const effective = effectiveKeyboard(
    preference,
    global ?? null,
    detectedKeyboard,
  );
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
        {allowed ? (
          <DeviceName
            original={originalName}
            custom={preferences?.customName}
            busy={preferencesBusy}
            error={preferencesError}
            onSave={onRename}
          />
        ) : (
          <div className="device-local-name">
            <span>{device.displayName}</span>
            <button
              type="button"
              className="size-9 alloy-button"
              disabled
              aria-label={t("Editar nome")}
            >
              <Pencil size={18} aria-hidden />
            </button>
          </div>
        )}
        {!allowed && (
          <p className="astro-capability">
            {t("A unidade não possui identidade persistente verificável.")}
          </p>
        )}
      </header>
      <AstroCard title="Identificação" className="vata-settings-card">
        <DeviceInformation>
          <Row title="Fabricante">Redragon</Row>
          <Row title="Modelo">K580RGB-PRO</Row>
          <Row title="Layout">{choices.keyboardLayout.abnt2}</Row>
          <Row title="Conexão">USB</Row>
          <Row title="ID USB">0c45:5004</Row>
          <Row title="Revisão USB">1.05</Row>
        </DeviceInformation>
      </AstroCard>
      <AstroCard title="Preferências" className="vata-settings-card">
        <div className="astro-row">
          <label htmlFor={modeId}>{t("Representação do teclado")}</label>
          <Choice
            id={modeId}
            value={preference.mode}
            options={modes}
            disabled={!allowed}
            busy={preferencesBusy}
            onChange={choose}
          />
        </div>
        <div className="astro-row">
          <label htmlFor={layoutId}>{t("Layout")}</label>
          <Choice
            id={layoutId}
            value={effective.layout}
            options={choices.keyboardLayout}
            disabled={!allowed || !custom}
            busy={preferencesBusy}
            onChange={(layout) =>
              layout in choices.keyboardLayout &&
              pair(layout as KeyboardLayout, effective.format)
            }
          />
        </div>
        <div className="astro-row">
          <label htmlFor={formatId}>{t("Formato")}</label>
          <Choice
            id={formatId}
            value={effective.format}
            options={choices.keyboardFormat}
            disabled={!allowed || !custom}
            busy={preferencesBusy}
            onChange={(format) =>
              format in choices.keyboardFormat &&
              pair(effective.layout, format as KeyboardFormat)
            }
          />
        </div>
        <p className="astro-capability">
          {t(
            "Define só o desenho da prévia. Não altera o teclado, o layout do sistema nem as configurações do firmware.",
          )}
        </p>
        {!allowed ? (
          <p className="astro-capability">
            {t(
              "As preferências individuais exigem uma identidade verificável.",
            )}
          </p>
        ) : (
          preferencesError && (
            <p role="alert" className="astro-capability">
              {t(preferencesError)}
            </p>
          )
        )}
      </AstroCard>
    </div>
  );
}
