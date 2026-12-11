import type { ChannelState } from "./channel";
import type { Text } from "./i18n";

/** What the backend reports about the running build. */
export interface BuildIdentity {
  version: string;
  commit: string | null;
}

/** Value of the existing “Versão do Alloy Engine” row in Sobre
 * (RELEASE_POLICY §6): version and commit, plus the channel when it is not
 * Stable. A missing commit stays neutral instead of being guessed. */
export function buildVersionText(
  build: BuildIdentity | null | undefined,
  channel: ChannelState,
  t: (label: Text) => string,
): string {
  if (!build) return "—";
  const parts = [build.version, build.commit ?? t("Commit não identificado")];
  if (channel === "development") parts.push("Dev");
  else if (channel === "unavailable") parts.push(t("Canal não identificado"));
  return parts.join(" · ");
}
