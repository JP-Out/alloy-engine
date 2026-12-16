import { createLucideIcon, type IconNode } from "lucide-react";

/**
 * Ícone USB do Design System: o tridente vertical "USB · Tridente" do Figma
 * (componente `Ícones / Lucide`, `Icon=usb`, e `Connection Indicator`,
 * `Type=USB`). A Lucide não tem esse desenho (o `Usb` dela é diagonal), então
 * a geometria do Figma foi levada à grade de 24 da Lucide e o ícone aceita as
 * mesmas props (`size`, `strokeWidth`, `className`, `aria-*`).
 */
const usbIconNode: IconNode = [
  // Haste, seta e ramos num único traço, para que as junções não escureçam
  // quando a cor tiver transparência (como no vetor do Figma).
  [
    "path",
    {
      d: "M12 18.75V3M9 6l3-3 3 3M12 15H9a3.5 3.5 0 0 1-3.5-3.5v-.75M12 12h3.5a3 3 0 0 0 3-3v-.5",
      key: "usb-trident",
    },
  ],
  ["circle", { cx: "5.5", cy: "9.1", r: "1.65", key: "usb-circle" }],
  [
    "rect",
    {
      x: "16.9",
      y: "5.3",
      width: "3.2",
      height: "3.2",
      rx: ".4",
      key: "usb-square",
    },
  ],
  ["circle", { cx: "12", cy: "20.5", r: "1.75", key: "usb-base" }],
];

export const UsbIcon = createLucideIcon("usb-trident", usbIconNode);
