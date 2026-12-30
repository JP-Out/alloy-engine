import type { UpdateStatus } from "../../lib/contracts";
import type { Locale, Text } from "../../lib/i18n";

type Translate = (label: Text) => string;

/** Troca `{chave}` pelo valor, depois da tradução. */
export function fill(text: string, values: Record<string, string>) {
  return text.replace(/\{(\w+)\}/g, (whole, key: string) =>
    key in values ? values[key]! : whole,
  );
}

/** "hoje, 14:20", "ontem, 20:05" ou a data. */
export function checkedText(
  seconds: number,
  now: Date,
  locale: Locale,
  t: Translate,
) {
  const date = new Date(seconds * 1000);
  const time = date.toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
  });
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (date.toDateString() === now.toDateString())
    return fill(t("hoje, {time}"), { time });
  if (date.toDateString() === yesterday.toDateString())
    return fill(t("ontem, {time}"), { time });
  return date.toLocaleDateString(locale);
}

/** O aviso do cabeçalho só existe quando há algo a decidir. */
export function noticed(status: UpdateStatus | null) {
  return (
    status?.phase === "ready" ||
    status?.phase === "applying" ||
    status?.phase === "reverted"
  );
}

/** Recusa de Reiniciar e atualizar. Sem agente do polkit, a senha nem aparece. */
export function refusedText(status: UpdateStatus, t: Translate) {
  return t(
    status.needsPassword
      ? "Não foi possível atualizar. Nada mudou. Se a senha não foi pedida, atualize pelo comando de instalação."
      : "Não foi possível atualizar. Nada mudou.",
  );
}

/** Situação na linha Atualizações das Configurações. */
export function updateDetail(
  status: UpdateStatus,
  now: Date,
  locale: Locale,
  t: Translate,
): string {
  const version = status.version ?? "";
  const when =
    status.checkedAt === null
      ? null
      : checkedText(status.checkedAt, now, locale, t);
  switch (status.phase) {
    case "unavailable":
      return t("Esta instalação não se atualiza sozinha.");
    case "checking":
      return t("Procurando…");
    case "downloading": {
      const text = fill(t("Baixando a {version}…"), { version });
      return status.progress === null ? text : `${text} ${status.progress}%`;
    }
    case "ready":
      return fill(t("{version} pronta para instalar"), { version });
    case "applying":
      return t("Reiniciando…");
    case "failed":
      if (status.version)
        return fill(t("Não foi possível baixar a {version}. Nada mudou."), {
          version,
        });
      return when
        ? fill(t("Sem conexão. A última conferência foi {when}"), { when })
        : t("Sem conexão.");
    case "reverted":
      return fill(t("A {version} não abriu"), { version });
    case "current":
      return when
        ? fill(t("Você tem a versão mais nova. Conferido {when}"), { when })
        : t("Ainda não conferido.");
  }
}
