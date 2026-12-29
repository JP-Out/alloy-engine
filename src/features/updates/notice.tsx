import * as Popover from "@radix-ui/react-popover";
import { Download } from "lucide-react";
import { useContext, useId, useState } from "react";
import { Button } from "../../components/ui/button";
import { LocaleContext, useText } from "../../lib/i18n";
import { openReleaseNotes } from "../../lib/ipc";
import { useLeaveRef } from "../../lib/motion";
import { usePendingKeys } from "../vata/keys-store";
import { fill, noticed } from "./model";
import type { UpdateStore } from "./use-updates";

/**
 * Botão do cabeçalho e painel da versão nova (REF-089). Só aparece quando há
 * algo a decidir; baixar e conferir não mostram nada aqui.
 */
export function UpdateNotice({ store }: { store: UpdateStore }) {
  const { status } = store;
  if (!status || !noticed(status)) return null;
  return <Notice store={store} />;
}

function Notice({ store }: { store: UpdateStore }) {
  const t = useText();
  const locale = useContext(LocaleContext);
  const pendingKeys = usePendingKeys();
  const title = useId();
  const panel = useLeaveRef<HTMLDivElement>();
  const status = store.status!;
  const reverted = status.phase === "reverted";
  // A volta para a versão anterior se explica sozinha, uma vez.
  const [open, setOpen] = useState(reverted);
  const applying = status.phase === "applying";
  const version = status.version ?? "";
  const values = { version: status.current };
  const label = reverted
    ? fill(t("A {version} não abriu"), { version })
    : t("Atualização pronta");
  const notes = locale === "en" ? status.notesEn : status.notes;
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <Button
          variant="ghost"
          className="update-trigger"
          aria-label={label}
          data-reverted={reverted || undefined}
        >
          <Download aria-hidden size={18} />
          <span>{label}</span>
        </Button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          ref={panel}
          className="alloy-popover update-panel"
          align="end"
          sideOffset={6}
          collisionPadding={16}
          aria-labelledby={title}
          onOpenAutoFocus={(event) => {
            // O foco vai ao painel, e não ao primeiro botão, com contorno.
            event.preventDefault();
            (event.currentTarget as HTMLElement).focus({ preventScroll: true });
          }}
        >
          <h2 id={title}>{reverted ? label : `Alloy Engine ${version}`}</h2>
          <p className="update-current">
            {fill(
              t(
                reverted
                  ? "O Alloy voltou para a {version}."
                  : "Já baixada. Você usa a {version}.",
              ),
              values,
            )}
          </p>
          {reverted ? (
            <p>
              {t(
                "Nada foi perdido: seus ajustes e presets são os mesmos de antes.",
              )}
            </p>
          ) : (
            <>
              {pendingKeys && (
                <p>
                  {t(
                    "O teclado tem cores ainda não gravadas. Reiniciar agora as descarta.",
                  )}
                </p>
              )}
              {status.needsPassword && (
                <p>
                  {t(
                    "Esta versão muda o acesso aos aparelhos. O sistema vai pedir a sua senha uma vez.",
                  )}
                </p>
              )}
              {!pendingKeys && !status.needsPassword && notes.length > 0 && (
                <ul>
                  {notes.map((note) => (
                    <li key={note}>{note}</li>
                  ))}
                </ul>
              )}
              <button
                type="button"
                className="update-link"
                onClick={() => void openReleaseNotes().catch(() => undefined)}
              >
                {t("Ver todas as novidades")}
              </button>
            </>
          )}
          {store.refused && (
            <p className="update-refused" role="alert">
              {t("Não foi possível atualizar. Nada mudou.")}
            </p>
          )}
          <div className="update-actions">
            <Button
              disabled={applying}
              onClick={() => {
                setOpen(false);
                if (reverted) store.dismiss();
              }}
            >
              {t(reverted ? "Fechar" : "Depois")}
            </Button>
            <Button
              className="update-primary"
              disabled={applying}
              onClick={store.apply}
            >
              {t(
                applying
                  ? "Reiniciando…"
                  : reverted
                    ? "Tentar de novo"
                    : "Reiniciar e atualizar",
              )}
            </Button>
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}
