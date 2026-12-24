import {
  Cable,
  Headphones,
  Keyboard,
  Mouse,
  type LucideIcon,
} from "lucide-react";
import type { DeviceAppearance, DeviceModel } from "./contracts";

export interface DeviceVisual {
  /** Desenho inicial do modelo; `null` para um periférico sem imagem. */
  original: DeviceAppearance | null;
  /** Categoria de tamanho da imagem na Home e nas Configurações. */
  width: "compact" | "wide";
  /** No lugar da imagem que falta ou não carrega (REF-045). */
  icon: LucideIcon;
}

/**
 * Imagem inicial e substituto de todo periférico que pode aparecer no sistema.
 * O tipo exige uma entrada por modelo do contrato, inclusive o não
 * identificado.
 */
export const deviceVisuals: Record<DeviceModel, DeviceVisual> = {
  astro_a50_gen4_pc_xbox: {
    original: {
      kind: "headset",
      finish: "teal",
      wireless: true,
      microphone: true,
    },
    width: "compact",
    icon: Headphones,
  },
  redragon_vata_pro_abnt2: {
    original: {
      kind: "keyboard",
      finish: "teal",
      wireless: false,
      numpad: true,
    },
    width: "wide",
    icon: Keyboard,
  },
  logitech_superlight2_dex: {
    original: { kind: "mouse", finish: "teal", wireless: true },
    width: "compact",
    icon: Mouse,
  },
  unknown: { original: null, width: "compact", icon: Cable },
};

/** Os 70 desenhos Alloy Core (REF-065); só o endereço entra no aplicativo. */
const drawings = import.meta.glob<string>("../assets/alloy-core/*.svg", {
  eager: true,
  query: "?url",
  import: "default",
});

export function drawingName(appearance: DeviceAppearance) {
  const name = [
    appearance.kind,
    appearance.finish,
    appearance.wireless ? "wireless" : "wired",
  ];
  if (appearance.kind === "headset")
    name.push(appearance.microphone ? "mic" : "no-mic");
  if (appearance.kind === "keyboard")
    name.push(appearance.numpad ? "numpad" : "compact");
  return name.join("-");
}

/** A escolha salva ou, sem ela, o desenho inicial do modelo. */
export function effectiveAppearance(
  model: DeviceModel,
  chosen: DeviceAppearance | null | undefined,
) {
  const { original } = deviceVisuals[model];
  return chosen?.kind === original?.kind ? (chosen ?? original) : original;
}

/** Cópia da imagem do usuário, entregue pelo protocolo interno do Alloy. */
export const devicePicture = (id: string) => `alloy-image://localhost/${id}`;

/** Endereço da imagem do periférico; `null` se ele não tem nenhuma. */
export function deviceImage(
  model: DeviceModel,
  chosen?: DeviceAppearance | null,
) {
  const appearance = effectiveAppearance(model, chosen);
  if (!appearance) return null;
  return (
    drawings[`../assets/alloy-core/${drawingName(appearance)}.svg`] ?? null
  );
}
