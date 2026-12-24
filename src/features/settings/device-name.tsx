import { Palette } from "lucide-react";
import { useState, type RefObject } from "react";
import { DeviceImage } from "../../components/device-image";
import { Button } from "../../components/ui/button";
import type { DeviceModel, LocalDevicePreference } from "../../lib/contracts";
import { deviceVisuals } from "../../lib/device-visuals";
import { useText, type Text } from "../../lib/i18n";
import type { Personalization } from "../../lib/ipc";
import { DeviceEditor } from "./device-editor";

type Editing = {
  model: Exclude<DeviceModel, "unknown">;
  original: string;
  preferences: LocalDevicePreference | undefined;
  busy: boolean;
  error: Text | null;
  onSave: (next: Personalization) => Promise<boolean>;
};

/**
 * Nome de exibição do dispositivo. `editable` vem de `personalizable`: a
 * unidade tem identidade persistente ou o modelo reconhecido guarda as
 * preferências. Sem isso, mostra só o nome original, sem o botão de editar, e
 * a tela informa o motivo com `IdentityRequired`.
 */
function DeviceName({ editable, ...props }: Editing & { editable: boolean }) {
  const t = useText();
  const [editing, setEditing] = useState(false);
  const { original, preferences, busy } = props;
  return (
    <>
      <div className="device-local-name">
        <span className="font-semibold">
          {(editable && preferences?.customName) || original}
        </span>
        {editable && (
          <Button
            variant="ghost"
            size="icon"
            aria-label={t("Editar dispositivo")}
            data-tooltip={t("Editar dispositivo")}
            disabled={busy}
            onClick={() => setEditing(true)}
          >
            <Palette size={18} aria-hidden />
          </Button>
        )}
      </div>
      {editable && editing && (
        <DeviceEditor {...props} onClose={() => setEditing(false)} />
      )}
    </>
  );
}

/** Tamanho da imagem nas Configurações, pela categoria visual do modelo. */
const identityImage = {
  compact: { width: 125, height: 125 },
  wide: { width: 418, height: 166 },
} as const;

/**
 * REF-046: topo das Configurações de qualquer periférico, o mesmo elemento
 * para todos: o título da visão (com o foco da navegação), a imagem escolhida,
 * o nome com o botão de editar e, sem reconhecimento, o motivo. Tamanhos e espaçamentos
 * vêm só de `.device-settings-top` e `.device-identity`; a imagem segue a
 * categoria visual do modelo (`deviceVisuals`), sem ajuste por tela.
 */
export function DeviceSettingsTop({
  heading,
  editable,
  ...editing
}: Editing & {
  heading: RefObject<HTMLHeadingElement | null>;
  editable: boolean;
}) {
  const t = useText();
  const { model, preferences } = editing;
  const visual = deviceVisuals[model];
  return (
    <header className="device-settings-top">
      <h1 ref={heading} tabIndex={-1} className="text-view font-semibold">
        {t("Configurações")}
      </h1>
      <div className="device-identity" data-size={visual.width}>
        <DeviceImage
          model={model}
          appearance={preferences?.appearance}
          picture={preferences?.picture}
          {...identityImage[visual.width]}
        />
        <DeviceName editable={editable} {...editing} />
        {!editable && <IdentityRequired className="astro-capability" />}
      </div>
    </header>
  );
}

/** Motivo, junto ao nome, de o nome e as preferências não serem editáveis. */
export function IdentityRequired({ className }: { className: string }) {
  const t = useText();
  return (
    <p className={className}>
      {t("Nome e preferências indisponíveis: a unidade não foi reconhecida.")}
    </p>
  );
}
