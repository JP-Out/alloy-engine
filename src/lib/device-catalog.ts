import type { DeviceModel, KeyboardFormat, KeyboardLayout } from "./contracts";
import type { Text } from "./i18n";

/**
 * Constantes de cada modelo do catálogo: o que é igual em toda unidade do
 * modelo (REF-044). As telas não escrevem propriedades do periférico à mão:
 * leem daqui o que é do modelo e do estado lido o que muda por unidade
 * (firmware, porta, ID e revisão USB). Um periférico novo ganha uma entrada.
 */
export interface ModelEntry {
  manufacturer: string;
  model: string;
  /** Como o periférico chega ao computador, quando o modelo o define. */
  connection?: Text;
  /** Layout e formato físicos de um teclado. */
  keyboard?: { layout: KeyboardLayout; format: KeyboardFormat };
}

export const deviceCatalog = {
  astro_a50_gen4_pc_xbox: {
    manufacturer: "ASTRO Gaming",
    model: "A50 Gen 4",
    connection: "Sem fio",
  },
  redragon_vata_pro_abnt2: {
    manufacturer: "Redragon",
    model: "K580RGB-PRO",
    keyboard: { layout: "abnt2", format: "full_size" },
  },
  logitech_superlight2_dex: {
    manufacturer: "Logitech",
    model: "PRO X SUPERLIGHT 2 DEX",
  },
} as const satisfies Record<Exclude<DeviceModel, "unknown">, ModelEntry>;

/** Entrada do modelo; `null` para um periférico fora do catálogo. */
export function modelEntry(model: DeviceModel): ModelEntry | null {
  return model === "unknown" ? null : deviceCatalog[model];
}
