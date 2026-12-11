import type {
  DeviceSnapshot,
  EqMemorySnapshot,
  EqRecordFailure,
  SaveBlock,
} from "../../../lib/contracts";
import type { Text } from "../../../lib/i18n";

export const saveBlockText: Record<SaveBlock, Text> = {
  unstable_read:
    "A memória mudou entre as leituras. Nada foi gravado. Leia a memória novamente.",
  native_pending:
    "Há ajustes nativos com valor ativo diferente do gravado. Nada foi gravado.",
  invalid_target: "Escolha um slot fora de uso. Nada foi gravado.",
  pending_outside_target:
    "Outro slot tem alterações pendentes. Nada foi gravado.",
  protected_name:
    "O nome deste slot tem dados adicionais protegidos. Nada foi gravado.",
  nothing_to_save: "Este slot não tem alterações pendentes.",
  active_slot_changed:
    "O slot em uso mudou desde o backup da operação. Restaure o slot original antes de gravar. Nada foi gravado.",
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

export const saveOutcomeText: Record<"confirmed" | "aborted", Text> = {
  confirmed:
    "Gravação confirmada por releitura. Para confirmar a persistência, desligue o headset, reconecte a base e leia a memória.",
  aborted:
    "A gravação foi cancelada antes do envio. Nenhum comando foi enviado ao headset.",
};

/** Alerts that stay visible while the snapshot describes them. */
export function memoryAlerts(state: EqMemorySnapshot | null): Text[] {
  const alerts: Text[] = [];
  if (state?.recordFailure) alerts.push(recordFailureText[state.recordFailure]);
  if (state?.recovery?.persistent) alerts.push(indeterminateText);
  return alerts;
}

/** SAVE_VALUES needs the explicit acceptance of the residual risks. */
export const confirmAllowed = (kind: string, acknowledged: boolean) =>
  kind !== "save" || acknowledged;

/** **Ler memória** stays available while the access is unknown or permitted:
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
