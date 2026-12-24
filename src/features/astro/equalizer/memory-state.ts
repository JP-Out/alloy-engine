import type {
  DeviceSnapshot,
  EqMemory,
  EqMemorySnapshot,
  EqRecordFailure,
  EqSlotBanks,
  NativeSetting,
  PendingNative,
  SaveBlock,
} from "../../../lib/contracts";
import type { Text } from "../../../lib/i18n";
import { sameBands } from "./model.ts";

/** Motivos de recusa. O diálogo cuida de `confirmation_required`, e a falha na
 * gravação, com o número do slot, de `not_persisted`. */
export const saveBlockText: Record<
  Exclude<SaveBlock, "confirmation_required" | "not_persisted">,
  Text
> = {
  unstable_read:
    "A memória mudou entre as leituras. Nada foi gravado. Tente novamente.",
  native_unread:
    "Os ajustes do headset não puderam ser conferidos. Nada foi gravado.",
  invalid_target: "Este slot não existe no headset. Nada foi gravado.",
  protected_name:
    "O nome deste slot tem dados adicionais protegidos. Nada foi gravado.",
  nothing_to_save: "Este slot não tem alterações pendentes.",
  pending_record:
    "Há uma gravação pendente sem desfecho registrado nesta inicialização do sistema, feita por esta ou por outra instância do Alloy Engine. Nada foi gravado.",
};

export const recordFailureText: Record<EqRecordFailure, Text> = {
  backup:
    "Não foi possível gravar o registro de recuperação no disco. Nenhum comando foi enviado ao headset.",
  outcome:
    "O resultado da gravação não pôde ser registrado no disco. O registro pendente foi mantido. Novas alterações físicas ficam bloqueadas até reconectar a base.",
  abort:
    "A gravação foi cancelada antes do envio, mas o cancelamento não pôde ser registrado no disco. Nenhum comando foi enviado ao headset.",
  usb_block:
    "Não foi possível ler ou gravar os bloqueios de conexão do ASTRO no disco. Alterações físicas ficam bloqueadas e as conexões afetadas continuam em quarentena. Verifique a pasta astro-usb-blocked e reconecte a base antes de reiniciar o Alloy.",
};

export const indeterminateText: Text =
  "A gravação não foi confirmada e o resultado no headset é indeterminado. O Alloy não repete o envio. Reconecte a base e inspecione a memória antes de qualquer nova alteração.";

/** How a physical save ended, from the snapshot the worker returned. */
export type SaveOutcome = "confirmed" | "blocked" | "aborted" | "indeterminate";

export function saveOutcome(next: EqMemorySnapshot): SaveOutcome {
  if (next.recovery?.persistent) return "indeterminate";
  if (next.saveBlock) return "blocked";
  // Every failure after the transmission leaves a persistent recovery. Any
  // other failure happened before SAVE_VALUES left the process.
  return next.availability === "available" ? "confirmed" : "aborted";
}

/** Alerts that stay visible while the snapshot describes them. */
export function memoryAlerts(state: EqMemorySnapshot | null): Text[] {
  const alerts: Text[] = [];
  if (state?.recordFailure) alerts.push(recordFailureText[state.recordFailure]);
  if (state?.recovery?.persistent) alerts.push(indeterminateText);
  return alerts;
}

/** Ajustes nativos, com os nomes que os controles do Alloy usam. */
const settingLabel: Record<NativeSetting, Text> = {
  sidetone: "Retorno de voz",
  alerts: "Volume dos alertas",
  noise_gate: "Noise Gate",
  mic_eq: "Equalizador do microfone",
  default_balance: "Balanço padrão",
  mic_level: "Nível do microfone",
  chat_level: "Nível do Chat",
  game_level: "Nível do Game",
  aux_level: "Nível do auxiliar",
  mic_gain: "Ganho do microfone",
};

const noiseGates: Text[] = ["Transmissão", "Noturno", "Casa", "Torneio"];

/** Um valor lido do headset, como os controles do Alloy o mostram. */
export function settingValue(
  setting: NativeSetting,
  raw: number,
  t: (text: Text) => string,
) {
  if (setting === "noise_gate" && noiseGates[raw]) return t(noiseGates[raw]);
  // Valores de fábrica do microfone e do balanço não têm unidade conhecida.
  if (["noise_gate", "mic_eq", "default_balance"].includes(setting))
    return String(raw);
  return `${raw}%`;
}

export function pendingSetting(
  { setting, active, saved }: PendingNative,
  t: (text: Text) => string,
) {
  const value = (raw: number) => settingValue(setting, raw, t);
  return {
    label: t(settingLabel[setting]),
    detail: `${t("Será gravado")} · ${t("agora")} ${value(active)} · ${t("gravado")} ${value(saved)}`,
  };
}

/** O banco ativo do slot difere do gravado, conforme a última leitura. */
export const unsaved = ({ active, saved }: EqSlotBanks) =>
  active.name !== saved.name || !sameBands(active.bands, saved.bands);

/** The memory is read when the Equalizer opens (REF-012), and **Ler memória**
 * is offered after a failure, while the access is unknown or permitted:
 * a failed attempt explains itself and can be repeated. A denial already known
 * from the device metadata disables it; the backend refuses that read the same
 * way, and a new ACL changes the access and remounts the panel. */
export const memoryReadable = (
  device: Pick<DeviceSnapshot, "connection" | "access"> | undefined,
  demo: boolean,
) =>
  device?.connection === "connected" &&
  (demo || device.access !== "permission_denied");

export const firmwareText: Text =
  "Firmware não validado para alterar a memória do headset.";

/** Se o preset aberto pode ser ouvido (REF-060). `unread`: a memória ainda está
 * sendo lida; sem ela não há o que devolver ao slot depois. */
export function previewAccess(
  device: Pick<DeviceSnapshot, "connection" | "access" | "headset"> | undefined,
  demo: boolean,
  {
    snapshot,
    memory,
    inUse,
    unread,
  }: {
    snapshot: EqMemorySnapshot | null;
    memory: EqMemory | null;
    inUse: number | null;
    unread: boolean;
  },
): "ready" | "unread" | "unavailable" {
  if (!memoryReadable(device, demo) || device?.headset === "disconnected")
    return "unavailable";
  if (snapshot?.availability === "stale" || unread) return "unread";
  return snapshot?.availability === "available" &&
    memory &&
    inUse &&
    !snapshot.preview &&
    (demo || canChangeMemory(snapshot))
    ? "ready"
    : "unavailable";
}

/** Physical changes need the gates, the shared safety, no interruption, no
 * unrecorded outcome and durable USB blocks. */
export const canChangeMemory = (state: EqMemorySnapshot | null) =>
  Boolean(state?.writable) &&
  ["ready", "not_required"].includes(
    state?.physicalSafety?.state ?? "not_required",
  ) &&
  !state?.recovery?.interrupted &&
  state?.recordFailure !== "outcome" &&
  state?.recordFailure !== "usb_block";
