import {
  Cable,
  Headphones,
  Keyboard,
  Mouse,
  type LucideIcon,
} from "lucide-react";
import headsetImage from "../assets/headset-demo.webp";
import keyboardImage from "../assets/keyboard-demo.webp";
import mouseImage from "../assets/mouse-demo.webp";
import type { DeviceModel } from "./contracts";

export interface DeviceVisual {
  /** Foto do modelo; `null` para um periférico sem foto. */
  source: string | null;
  /** Categoria de tamanho da foto na Home e nas Configurações. */
  width: "compact" | "wide";
  /** No lugar da foto que falta ou não carrega (REF-045). */
  icon: LucideIcon;
}

/**
 * Foto e substituto de todo periférico que pode aparecer no sistema. O tipo
 * exige uma entrada por modelo do contrato, inclusive o não identificado.
 */
export const deviceVisuals: Record<DeviceModel, DeviceVisual> = {
  astro_a50_gen4_pc_xbox: {
    source: headsetImage,
    width: "compact",
    icon: Headphones,
  },
  redragon_vata_pro_abnt2: {
    source: keyboardImage,
    width: "wide",
    icon: Keyboard,
  },
  logitech_superlight2_dex: {
    source: mouseImage,
    width: "compact",
    icon: Mouse,
  },
  unknown: { source: null, width: "compact", icon: Cable },
};
