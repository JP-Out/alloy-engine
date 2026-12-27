import { Download, FileText, RotateCcw, Upload } from "lucide-react";
import { flushSync } from "react-dom";
import {
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Button } from "../../components/ui/button";
import type {
  DeviceId,
  DeviceSnapshot,
  DiagnosticEntry,
  GlobalSettings,
  InventorySource,
  PendingImport,
} from "../../lib/contracts";
import { errorText, LocaleContext, useText, type Text } from "../../lib/i18n";
import {
  applySettingsImport,
  discardSettingsImport,
  exportDiagnostics,
  exportSettings,
  listDiagnostics,
  previewSettingsImport,
  resetSettings,
} from "../../lib/ipc";
import { Select } from "../../components/ui/select";
import { Choice, SettingsDialog, SettingsRow } from "./controls";
import { choices, settingsLabels, type VisibleSetting } from "./options";
import type { useSettings } from "./use-settings";

type Mode = "reset" | "export" | "import" | "logs" | "export-logs";

const importConflictMessage =
  "As preferências mudaram. Selecione o arquivo novamente para gerar uma nova prévia.";

const ranges = {
  "1": "Últimas 24 horas",
  "7": "Últimos 7 dias",
  "30": "Últimos 30 dias",
} as const;

export function DataSettings({
  store,
  devices,
  inventorySource,
  onReveal,
}: {
  store: ReturnType<typeof useSettings>;
  devices: DeviceSnapshot[];
  inventorySource: InventorySource | undefined;
  /** Encerra a pesquisa, que pode estar escondendo estas linhas. */
  onReveal: () => void;
}) {
  const t = useText();
  const locale = useContext(LocaleContext);
  const importTrigger = useRef<HTMLButtonElement>(null);
  const importNotice = useRef<HTMLParagraphElement>(null);
  const failure = useRef<HTMLParagraphElement>(null);
  const importNoticeId = useId();
  const associationId = useId();
  const [dialog, setDialog] = useState<Mode | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<Text | null>(null);
  const [error, setError] = useState<Text | null>(null);
  const [preview, setPreview] = useState<PendingImport | null>(null);
  const [selected, setSelected] = useState<Record<string, DeviceId>>({});
  const [days, setDays] = useState<keyof typeof ranges>("7");
  const [logs, setLogs] = useState<DiagnosticEntry[] | null>(null);
  const showingLogs = dialog === "logs" || dialog === "export-logs";
  const importConflict = !dialog && error === importConflictMessage;

  useLayoutEffect(() => {
    if (importConflict)
      importNotice.current?.scrollIntoView({
        block: "nearest",
        behavior: "instant",
      });
  }, [importConflict]);

  useEffect(() => {
    if (!showingLogs) return;
    let active = true;
    listDiagnostics(Number(days)).then(
      (data) => {
        if (active) setLogs(data);
      },
      (reason: unknown) => {
        if (active) setError(errorText(reason));
      },
    );
    return () => {
      active = false;
    };
  }, [showingLogs, days]);

  function open(mode: Mode) {
    setMessage(null);
    setError(null);
    setLogs(null);
    setDialog(mode);
  }

  function close() {
    if (preview)
      void discardSettingsImport(preview.token).catch(() => undefined);
    setDialog(null);
    setPreview(null);
    setSelected({});
    if (dialog === "import") {
      queueMicrotask(() =>
        importTrigger.current?.focus({ preventScroll: true }),
      );
    }
  }

  // A pesquisa pode mudar com o seletor de arquivos aberto. A prévia e a falha
  // não aparecem num card escondido, e a página ficaria presa num modal
  // invisível: a linha volta à tela antes, já com o foco que o diálogo devolve.
  function revealImport() {
    const trigger = importTrigger.current;
    if (!trigger?.closest("[hidden]")) return false;
    flushSync(onReveal);
    trigger.scrollIntoView({ block: "center", behavior: "instant" });
    trigger.focus({ preventScroll: true });
    return true;
  }

  async function pickImport() {
    setError(null);
    setMessage(null);
    setBusy(true);
    let hasPreview = false;
    try {
      const pending = await previewSettingsImport();
      if (pending) {
        hasPreview = true;
        revealImport();
        setPreview(pending);
        open("import");
      }
    } catch (reason) {
      const revealed = revealImport();
      flushSync(() => setError(errorText(reason)));
      if (revealed)
        failure.current?.scrollIntoView({
          block: "nearest",
          behavior: "instant",
        });
    } finally {
      setBusy(false);
      if (!hasPreview) importTrigger.current?.focus({ preventScroll: true });
    }
  }

  async function confirm() {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      let success = false;
      let feedback: Text = "Não foi possível concluir a operação.";
      switch (dialog) {
        case "import":
          if (!preview) return;
          success = await store.write(
            () =>
              applySettingsImport(
                preview.token,
                Object.entries(selected)
                  .filter(([, id]) => Boolean(id))
                  .map(([reference, id]) => ({ reference, id })),
              ),
            () => {
              close();
              setError(importConflictMessage);
            },
          );
          feedback = "Configurações importadas.";
          break;
        case "reset":
          success = await store.write(resetSettings);
          feedback = "Preferências restauradas.";
          break;
        case "export":
          success = await exportSettings();
          feedback = "Configurações exportadas.";
          break;
        case "export-logs":
          success = await exportDiagnostics(Number(days));
          feedback = "Registros exportados.";
          break;
        default:
          return;
      }
      if (success) {
        setMessage(feedback);
        close();
      } else if (dialog === "export" || dialog === "export-logs") {
        close();
      }
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  function displayValue(
    name: keyof GlobalSettings,
    value: string | number | boolean,
  ) {
    const options = choices[name as keyof typeof choices] as
      Record<string, Text> | undefined;
    if (typeof value === "string" && options?.[value]) return t(options[value]);
    if (typeof value === "boolean") return value ? "✓" : "—";
    return name === "batteryThreshold" ? `${value}%` : String(value);
  }

  const changed = Object.entries(preview?.preview.patch ?? {}).filter(
    ([key, value]) =>
      key in settingsLabels &&
      store.snapshot?.settings[key as VisibleSetting] !== value,
  );
  const disabled = busy || store.pending;
  const errorLabel = error ?? (dialog ? store.error : null);
  return (
    <>
      <SettingsRow label="Exportar configurações">
        {({ id }) => (
          <Button
            id={id}
            className="settings-action"
            disabled={disabled}
            onClick={() => open("export")}
          >
            <Download size={16} aria-hidden />
            {t("Exportar")}
          </Button>
        )}
      </SettingsRow>
      <SettingsRow label="Importar configurações">
        {({ id }) => (
          <Button
            id={id}
            className="settings-action"
            ref={importTrigger}
            aria-describedby={importConflict ? importNoticeId : undefined}
            aria-disabled={disabled || undefined}
            onClick={() => {
              if (!disabled) void pickImport();
            }}
          >
            <Upload size={16} aria-hidden />
            {t("Importar")}
          </Button>
        )}
      </SettingsRow>
      {importConflict && (
        <p
          ref={importNotice}
          id={importNoticeId}
          className="my-2 text-sm text-error"
          role="alert"
        >
          {t(importConflictMessage)}
        </p>
      )}
      <SettingsRow label="Registros do aplicativo">
        {({ id }) => (
          <Button
            id={id}
            className="settings-action"
            disabled={disabled}
            onClick={() => open("logs")}
          >
            <FileText size={16} aria-hidden />
            {t("Consultar")}
          </Button>
        )}
      </SettingsRow>
      <SettingsRow label="Exportar registros">
        {({ id }) => (
          <Button
            id={id}
            className="settings-action"
            disabled={disabled}
            onClick={() => open("export-logs")}
          >
            <Download size={16} aria-hidden />
            {t("Exportar")}
          </Button>
        )}
      </SettingsRow>
      <SettingsRow label="Restaurar padrões">
        {({ id }) => (
          <Button
            id={id}
            className="settings-action settings-danger"
            disabled={disabled}
            onClick={() => open("reset")}
          >
            <RotateCcw size={16} aria-hidden />
            {t("Restaurar")}
          </Button>
        )}
      </SettingsRow>
      {message && (
        <p className="settings-section-note" role="status">
          {t(message)}
        </p>
      )}
      {!dialog && error && !importConflict && (
        <p ref={failure} className="text-error" role="alert">
          {t(error)}
        </p>
      )}
      {dialog && (
        <SettingsDialog
          label={
            dialog === "reset"
              ? "Restaurar padrões"
              : dialog === "import"
                ? "Prévia de importação"
                : dialog === "export"
                  ? "Exportar configurações"
                  : dialog === "logs"
                    ? "Registros do aplicativo"
                    : "Exportar registros"
          }
          busy={busy}
          onClose={close}
        >
          {dialog === "reset" && (
            <p>
              {t(
                inventorySource === "simulation"
                  ? "Isso restaura as preferências globais e remove nomes personalizados, aparências, imagens importadas, exceções locais e a ordem personalizada. Histórico e registros são preservados."
                  : "Isso restaura as preferências globais e remove nomes, aparências, imagens importadas e preferências salvos por modelo. Histórico, registros e preferências individuais de demonstração são preservados.",
              )}
            </p>
          )}
          {dialog === "export" && (
            <p>
              {t(
                inventorySource === "simulation"
                  ? "O arquivo de configurações inclui os nomes personalizados fornecidos por você."
                  : "O arquivo contém as preferências globais.",
              )}
            </p>
          )}
          {dialog === "import" && preview && (
            <div className="settings-dialog-content">
              <h3 className="font-semibold">{t("Preferências alteradas")}</h3>
              <dl className="settings-preview">
                {changed.map(([key, value]) => (
                  <div key={key}>
                    <dt>{t(settingsLabels[key as VisibleSetting])}</dt>
                    <dd>{displayValue(key as keyof GlobalSettings, value)}</dd>
                  </div>
                ))}
              </dl>
              {changed.length === 0 && (
                <p>{t("Nenhuma preferência global será alterada.")}</p>
              )}
              {preview.preview.ignoredFields.length > 0 && (
                <p>
                  {t("Campos ignorados")} ·{" "}
                  {preview.preview.ignoredFields.join(", ")}
                </p>
              )}
              {preview.preview.exceptions.map((exception, index) => (
                <div className="settings-association" key={exception.reference}>
                  <h3 className="font-semibold">{exception.reference}</h3>
                  {"customName" in exception && (
                    <p>
                      {t("Nome personalizado")} ·{" "}
                      {exception.customName ?? t("Nome original")}
                    </p>
                  )}
                  {exception.battery && (
                    <p>
                      {t("Política de bateria")} ·{" "}
                      {exception.battery.mode === "global"
                        ? t("Usar padrão global")
                        : exception.battery.mode === "disabled"
                          ? t("Desativar")
                          : `${exception.battery.threshold}%`}
                    </p>
                  )}
                  {exception.keyboard && (
                    <p>
                      {t("Representação do teclado")} ·{" "}
                      {exception.keyboard.mode === "global"
                        ? t("Usar padrão global")
                        : `${t(choices.keyboardLayout[exception.keyboard.layout])} · ${t(choices.keyboardFormat[exception.keyboard.format])}`}
                    </p>
                  )}
                  {exception.highlightKeys !== undefined && (
                    <p>
                      {t("Destacar teclas pressionadas")} ·{" "}
                      {exception.highlightKeys ? "✓" : "—"}
                    </p>
                  )}
                  <div className="settings-association-field">
                    <label
                      htmlFor={`${associationId}-${index}`}
                      id={`${associationId}-${index}-label`}
                    >
                      {t("Associar ao dispositivo")}
                    </label>
                    <Select
                      id={`${associationId}-${index}`}
                      labelledBy={`${associationId}-${index}-label`}
                      value={selected[exception.reference] ?? ""}
                      disabled={busy}
                      options={[
                        { value: "", label: t("Não importar esta exceção") },
                        ...devices
                          .filter(
                            (device) =>
                              (!exception.battery ||
                                device.model === "astro_a50_gen4_pc_xbox") &&
                              ((!exception.keyboard &&
                                exception.highlightKeys === undefined) ||
                                device.model === "redragon_vata_pro_abnt2"),
                          )
                          .map((device) => ({
                            value: device.id,
                            label: `${device.displayName} · ${device.id}`,
                            disabled: Object.entries(selected).some(
                              ([ref, id]) =>
                                ref !== exception.reference && id === device.id,
                            ),
                          })),
                      ]}
                      onChange={(next) =>
                        setSelected({
                          ...selected,
                          [exception.reference]: next,
                        })
                      }
                    />
                  </div>
                </div>
              ))}
            </div>
          )}
          {showingLogs && (
            <>
              <SettingsRow label="Intervalo de registros">
                {(props) => (
                  <Choice
                    {...props}
                    value={days}
                    options={ranges}
                    busy={busy}
                    onChange={(next) => {
                      setLogs(null);
                      setDays(next as keyof typeof ranges);
                    }}
                  />
                )}
              </SettingsRow>
              {logs?.length === 0 && (
                <p>{t("Nenhum registro neste intervalo.")}</p>
              )}
              {!!logs?.length && (
                <ul className="settings-log">
                  {logs.map((entry, index) => (
                    <li key={index}>
                      <time
                        dateTime={new Date(
                          entry.occurredAt * 1000,
                        ).toISOString()}
                      >
                        {new Date(entry.occurredAt * 1000).toLocaleString(
                          locale,
                        )}
                      </time>
                      <span>
                        {entry.level} · {entry.component} · {entry.code}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </>
          )}
          {errorLabel && (
            <p className="text-error" role="alert">
              {t(errorLabel)}
            </p>
          )}
          <div className="settings-dialog-actions">
            <Button onClick={close} disabled={busy}>
              {t(dialog === "logs" ? "Fechar" : "Cancelar")}
            </Button>
            {dialog !== "logs" && (
              <Button
                className={dialog === "reset" ? "settings-danger" : undefined}
                disabled={
                  disabled || (dialog === "export-logs" && logs === null)
                }
                onClick={() => void confirm()}
              >
                {t(
                  dialog === "reset"
                    ? "Restaurar"
                    : dialog === "import"
                      ? "Confirmar"
                      : "Exportar",
                )}
              </Button>
            )}
          </div>
        </SettingsDialog>
      )}
    </>
  );
}
