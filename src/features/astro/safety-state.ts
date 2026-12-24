import type {
  PhysicalSafety,
  ReleaseChannel,
  SafetyFailure,
} from "../../lib/contracts.ts";
import type { Text } from "../../lib/i18n.ts";

export const failureText: Record<SafetyFailure, Text> = {
  account: "A conta do usuário não tem um diretório pessoal válido.",
  privileges: "O Alloy Engine não opera o hardware como administrador.",
  ownership: "Um diretório ou registro de segurança pertence a outro usuário.",
  permissions:
    "Um diretório de segurança tem permissões abertas a outros usuários.",
  symbolic_link:
    "Um diretório ou registro de segurança foi substituído por um link ou outro tipo de arquivo.",
  storage:
    "Não foi possível ler, gravar ou sincronizar os registros de segurança no disco.",
  import_conflict:
    "Um registro antigo difere do registro compartilhado de mesmo nome. Inspecione as cópias marcadas como conflito.",
  unreadable_record:
    "Há um registro de segurança que esta versão não consegue interpretar.",
  runtime_directory:
    "O diretório de execução do usuário para as travas de dispositivo está ausente ou inseguro.",
};

const ownerText: Record<ReleaseChannel | "unknown", Text> = {
  stable: "Em uso pelo Alloy Engine.",
  development: "Em uso pelo Alloy Engine Dev.",
  unknown: "Em uso por outra instância do Alloy Engine.",
};

/** The texts describing a state that keeps physical controls closed. */
export function physicalSafetyText(state: PhysicalSafety | undefined): Text[] {
  switch (state?.state) {
    case "preparing":
      return [
        "Verificando os registros de segurança física. Os controles do headset ficam indisponíveis até o fim da verificação.",
      ];
    case "failed":
      return [
        "Controles físicos bloqueados. Todas as conexões continuam em quarentena.",
        failureText[state.reason],
      ];
    case "in_use":
      return [
        ownerText[state.owner ?? "unknown"],
        "Os controles físicos ficam desabilitados. Rascunhos e a biblioteca continuam editáveis.",
      ];
    default:
      return [];
  }
}

/** Only the user asks for another attempt. */
export const canRetrySafety = (state: PhysicalSafety | undefined) =>
  state?.state === "failed" || state?.state === "in_use";

export const physicalAllowed = (state: PhysicalSafety | undefined) =>
  state === undefined ||
  state.state === "ready" ||
  state.state === "not_required";
