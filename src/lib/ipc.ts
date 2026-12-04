import { invoke } from "@tauri-apps/api/core";
import {
  CONTRACT_VERSION,
  type HomeViewPreference,
  type HomeViewUpdate,
  type InventorySnapshot,
  type SimulationScenario,
  type ThemePreference,
  type ThemeUpdate,
} from "./contracts";

export async function loadInventory(scenario: SimulationScenario = "present") {
  const snapshot = await invoke<InventorySnapshot>("foundation_snapshot", {
    scenario,
  });
  if (
    snapshot.contractVersion !== CONTRACT_VERSION ||
    snapshot.source !== "simulation"
  ) {
    throw new Error("Inventário incompatível.");
  }
  return snapshot;
}

export function loadTheme() {
  return invoke<ThemePreference>("get_theme_preference");
}

export function saveTheme(request: ThemeUpdate) {
  return invoke<ThemePreference>("set_theme_preference", { request });
}

export function loadHomeView() {
  return invoke<HomeViewPreference>("get_home_view_preference");
}

export function saveHomeView(request: HomeViewUpdate) {
  return invoke<HomeViewPreference>("set_home_view_preference", { request });
}

export function isStaleRevision(error: unknown) {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    error.code === "stale_revision"
  );
}

export function describeError(error: unknown, fallback: string) {
  if (typeof error !== "object" || error === null || !("code" in error))
    return fallback;
  switch (error.code) {
    case "invalid_value":
      return "O valor informado é inválido.";
    case "stale_revision":
      return "O tema mudou em outra janela. Confira a escolha atual e tente novamente.";
    case "storage_failure":
      return "Não foi possível acessar as preferências locais.";
    case "incompatible_schema":
      return "Esta versão do Alloy não pode abrir o banco local.";
    case "simulation_failure":
      return "Falha simulada ao consultar o inventário.";
    default:
      return fallback;
  }
}
