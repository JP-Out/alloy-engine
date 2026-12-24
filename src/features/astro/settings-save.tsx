import {
  Check,
  CircleAlert,
  HardDrive,
  Info,
  LoaderCircle,
  RefreshCw,
} from "lucide-react";
import { useContext, useState, type ReactNode } from "react";
import { Button } from "../../components/ui/button";
import type {
  NativeSetting,
  PendingNative,
  SettingsSave,
} from "../../lib/contracts";
import { useText, type Text } from "../../lib/i18n";
import { Help, SafetyBlocked } from "./controls";
import { pendingSetting, settingValue } from "./equalizer/memory-state";
import { SaveDialog } from "./equalizer/save-dialog";
import { slotNumber } from "./equalizer/slot-session";
import { savesDirectly, shownSave } from "./settings-save-state";

const labels: Partial<Record<SettingsSave["state"], Text>> = {
  saving: "Gravando…",
  saved: "Gravado",
  unconfirmed: "Gravação não confirmada",
};

function StateIcon({ state }: { state: SettingsSave["state"] }) {
  switch (state) {
    case "saving":
      return <LoaderCircle size={14} aria-hidden className="eq-saving" />;
    case "saved":
      return <Check size={14} aria-hidden />;
    case "failed":
    case "unconfirmed":
      return <CircleAlert size={16} aria-hidden />;
    default:
      return <span className="eq-unsaved-dot" aria-hidden="true" />;
  }
}

function message(
  { state, settings, slots }: SettingsSave,
  t: (text: Text) => string,
): string | null {
  switch (state) {
    case "slots_pending":
      return slots.length === 1
        ? `${t("Grave ou restaure o slot")} ${slotNumber(slots[0]!)} ${t("para gravar este ajuste.")}`
        : t("Grave ou restaure os slots alterados para gravar este ajuste.");
    case "preview_pending":
      return `${t("A prévia de um preset foi interrompida. Restaure o slot")} ${slotNumber(slots[0]!)} ${t("para gravar este ajuste.")}`;
    case "failed":
      return t(
        "O ajuste não foi gravado. Ele vale agora, mas pode se perder se a base for desconectada.",
      );
    case "unconfirmed":
      return t("Reconecte a base para conferir o que ficou gravado.");
    case "reverted": {
      if (settings.length > 1)
        return t(
          "Os ajustes não foram gravados e voltaram aos valores anteriores.",
        );
      const [item] = settings;
      return `${pendingSetting(item!, t).label} ${t("não foi gravado e voltou a")} ${settingValue(item!.setting, item!.saved, t)}.`;
    }
    case "firmware_unvalidated":
      return t(
        "Gravação não validada para este firmware. O ajuste vale agora, mas pode se perder se a base for desconectada.",
      );
    case "disabled":
      return t(
        "Gravação desabilitada nesta execução. O ajuste vale agora, mas pode se perder se a base for desconectada.",
      );
    default:
      return null;
  }
}

/** Título de um grupo de ajustes do headset, com o estado da gravação ao lado
 * (REF-058). O Alloy grava sozinho; só uma falha ou uma pendência que ele não
 * fez pede o botão. */
export function SettingsSaveHeader({
  title,
  label,
  save: current,
  connecting,
  own,
  onSave,
  onOpenEqualizer,
}: {
  title: ReactNode;
  label: Text;
  save: SettingsSave | null | undefined;
  /** A base foi conectada há pouco e os ajustes esperam a primeira leitura. */
  connecting: boolean | undefined;
  /** Os ajustes deste grupo. */
  own: readonly NativeSetting[];
  onSave: (settings: PendingNative[]) => void;
  onOpenEqualizer: () => void;
}) {
  const t = useText();
  const blocked = useContext(SafetyBlocked);
  const [asked, setAsked] = useState(false);
  const save = shownSave(current, own);
  const asks = save?.state === "failed" || save?.state === "found";
  // Uma pendência que mudou de estado encerra a pergunta sobre ela.
  if (asked && !asks) setAsked(false);
  const text = save && message(save, t);
  const status =
    save && save.state !== "reverted"
      ? (labels[save.state] ?? "Não gravado")
      : null;
  const opens =
    save?.state === "slots_pending" || save?.state === "preview_pending";
  return (
    <div className="astro-save">
      <div className="astro-save-title">
        <span className="astro-label">
          {title}
          <Help
            label={label}
            text="O headset grava todos os ajustes de uma vez, inclusive Dolby, brilho e desligamento automático, que o Alloy não lê."
            Icon={Info}
          />
        </span>
        <span
          className="astro-save-state"
          role="status"
          data-state={connecting ? "connecting" : save?.state}
        >
          {connecting && (
            <>
              <LoaderCircle size={14} aria-hidden className="eq-saving" />
              {t("Conectando…")}
            </>
          )}
          {save && status && (
            <>
              <StateIcon state={save.state} />
              {t(status)}
            </>
          )}
        </span>
      </div>
      {/* Sempre presente, para o leitor de tela anunciar o texto que chega. */}
      <div className="astro-save-detail" data-empty={!text && !asks}>
        <p className="astro-capability" role="status">
          {text}
        </p>
        {opens && (
          <Button type="button" onClick={onOpenEqualizer}>
            {t("Abrir Equalizador")}
          </Button>
        )}
        {asks && (
          <Button
            type="button"
            disabled={blocked}
            onClick={() => {
              if (savesDirectly(save, own)) onSave(save.settings);
              else setAsked(true);
            }}
          >
            {save.state === "failed" ? (
              <RefreshCw size={16} aria-hidden />
            ) : (
              <HardDrive size={16} aria-hidden />
            )}
            {t(
              save.state === "failed"
                ? "Tentar novamente"
                : "Gravar no headset",
            )}
          </Button>
        )}
      </div>
      {asked && asks && (
        <SaveDialog
          pending={{ native: save.settings, slots: [] }}
          onCancel={() => setAsked(false)}
          onSave={() => {
            setAsked(false);
            onSave(save.settings);
          }}
        />
      )}
    </div>
  );
}
