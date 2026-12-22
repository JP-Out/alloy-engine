import { invoke } from "@tauri-apps/api/core";
import type {
  EqImportPreview,
  EqMemoryIntent,
  EqMemorySnapshot,
  EqPhysicalIntent,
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

export const listEqSlotNames = (id: string) =>
  invoke<(string | null)[]>("list_eq_slot_names", { id });

/** Guarda o nome só no Alloy; sem nome, volta a valer o lido do headset. */
export const renameEqSlot = (id: string, slot: number, name: string | null) =>
  invoke<(string | null)[]>("rename_eq_slot", { id, slot, name });

export const readEqMemory = (id: string, generation: number, observe = false) =>
  invoke<EqMemorySnapshot>("read_eq_memory", { id, generation, observe });

export const changeEqMemory = (
  id: string,
  generation: number,
  hidGeneration: number,
  expectedRevision: number,
  intent: EqPhysicalIntent,
) =>
  invoke<EqMemorySnapshot>("change_eq_memory", {
    id,
    generation,
    hidGeneration,
    expectedRevision,
    intent,
  });

export const simulateEqMemory = (
  id: string,
  generation: number,
  expectedRevision: number,
  intent: EqMemoryIntent,
) =>
  invoke<EqMemorySnapshot>("simulate_eq_memory", {
    id,
    generation,
    expectedRevision,
    intent,
  });
