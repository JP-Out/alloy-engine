import { invoke } from "@tauri-apps/api/core";
import type {
  EqImportPreview,
  EqPreset,
  EqPresetDraft,
  EqPresetEdit,
  EqPresetKey,
  EqPresetNamedAction,
  EqResponsePoint,
  EqResponseRequest,
} from "../../lib/contracts";

export const listEqPresets = () => invoke<EqPreset[]>("list_eq_presets");

export const createEqPreset = (request: EqPresetDraft) =>
  invoke<EqPreset>("create_eq_preset", { request });

export const editEqPreset = (request: EqPresetEdit) =>
  invoke<EqPreset>("edit_eq_preset", { request });

export const renameEqPreset = (request: EqPresetNamedAction) =>
  invoke<EqPreset>("rename_eq_preset", { request });

export const duplicateEqPreset = (request: EqPresetNamedAction) =>
  invoke<EqPreset>("duplicate_eq_preset", { request });

export const deleteEqPreset = (request: EqPresetKey) =>
  invoke<void>("delete_eq_preset", { request });

export const previewAstroeq = () =>
  invoke<EqImportPreview | null>("preview_astroeq");

export const importAstroeq = (text: string) =>
  invoke<EqPreset>("import_astroeq", { text });

export const exportEqPreset = (request: EqPresetKey) =>
  invoke<boolean>("export_eq_preset", { request });

export const calculateEqResponse = (request: EqResponseRequest) =>
  invoke<EqResponsePoint[]>("calculate_eq_response", { request });
