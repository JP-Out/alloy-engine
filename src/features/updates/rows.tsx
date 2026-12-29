import { useContext, useId, type ReactNode } from "react";
import { Button } from "../../components/ui/button";
import { LocaleContext, useText, type Text } from "../../lib/i18n";
import { Switch, useRowHidden } from "../settings/controls";
import { updateDetail } from "./model";
import type { UpdateStore } from "./use-updates";

const automaticHelp = "Desligado, o Alloy só confere quando você pedir.";

/** Linha da lista `dl` de Sobre, com descrição e um controle (REF-089). */
function Row({
  label,
  detail,
  children,
}: {
  label: Text;
  detail: string;
  children?: (props: { labelId: string; helpId: string }) => ReactNode;
}) {
  const t = useText();
  const id = useId();
  const labelId = `${id}-label`;
  const helpId = `${id}-help`;
  return (
    <div className="settings-row" hidden={useRowHidden(label)}>
      <dt className="settings-label">
        <span id={labelId}>{t(label)}</span>
        <p id={helpId}>{detail}</p>
      </dt>
      {children && <dd>{children({ labelId, helpId })}</dd>}
    </div>
  );
}

/** Situação da atualização e a escolha de baixar sozinho. */
export function UpdateRows({ store }: { store: UpdateStore }) {
  const t = useText();
  const locale = useContext(LocaleContext);
  const { status } = store;
  if (!status) return null;
  const phase = status.phase;
  const action = {
    unavailable: null,
    current: { label: "Buscar agora", run: store.search },
    checking: { label: "Cancelar", run: store.cancel },
    downloading: { label: "Cancelar", run: store.cancel },
    ready: { label: "Reiniciar e atualizar", run: store.apply },
    applying: null,
    failed: { label: "Tentar de novo", run: store.search },
    reverted: { label: "Tentar de novo", run: store.apply },
  }[phase] as { label: Text; run: () => void } | null;
  const detail = store.refused
    ? t("Não foi possível atualizar. Nada mudou.")
    : updateDetail(status, new Date(), locale, t);
  return (
    <>
      <Row label="Atualizações" detail={detail}>
        {action
          ? ({ helpId }) => (
              <Button
                className={phase === "ready" ? "update-primary" : undefined}
                aria-describedby={helpId}
                onClick={action.run}
              >
                {t(action.label)}
              </Button>
            )
          : undefined}
      </Row>
      <Row
        label="Baixar atualizações automaticamente"
        detail={t(automaticHelp)}
      >
        {({ labelId, helpId }) => (
          <Switch
            id={`${labelId}-switch`}
            labelledBy={labelId}
            describedBy={helpId}
            checked={status.automatic}
            disabled={phase === "unavailable"}
            onChange={store.setAutomatic}
          />
        )}
      </Row>
    </>
  );
}
