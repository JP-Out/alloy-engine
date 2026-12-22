import {
  AudioLines,
  Check,
  Copy,
  Pencil,
  SlidersHorizontal,
  Trash2,
  Upload,
} from "lucide-react";
import { useText } from "../../../lib/i18n";
import { ItemMenu, type MenuItem } from "./item-menu";
import { slotNumber } from "./slot-session";

const actions = [
  ["rename", "Renomear", Pencil],
  ["duplicate", "Duplicar", Copy],
  ["export", "Exportar", Upload],
  ["delete", "Excluir", Trash2],
] as const;

export type PresetAction = (typeof actions)[number][0];

export function PresetMenu({
  name,
  factory,
  disabled,
  selected,
  previewing,
  slot,
  onSelect,
  onApply,
  onAction,
}: {
  name: string;
  factory: boolean;
  disabled: boolean;
  selected: boolean;
  /** O headset toca este preset (REF-060). */
  previewing: boolean;
  /** Slot em uso no headset, pronto para receber as bandas do preset. */
  slot: number | null;
  onSelect: () => void;
  onApply: (slot: number) => void;
  onAction: (action: PresetAction) => void;
}) {
  const t = useText();
  const items: MenuItem<PresetAction | "apply">[] = actions
    .filter(
      ([action]) => !factory || action === "duplicate" || action === "export",
    )
    .map(([action, label, Icon]) => ({
      action,
      label: t(label),
      Icon,
      destructive: action === "delete",
    }));
  if (slot !== null)
    items.unshift({
      action: "apply",
      label: `${t("Aplicar ao slot")} ${slotNumber(slot)}`,
      Icon: SlidersHorizontal,
    });
  return (
    <ItemMenu
      className="eq-preset-row"
      selected={selected}
      name={name}
      optionsLabel={`${t("Opções do preset")} · ${name}`}
      disabled={disabled}
      items={items}
      onAction={(action) => {
        if (action !== "apply") onAction(action);
        else if (slot !== null) onApply(slot);
      }}
    >
      <button
        type="button"
        className="eq-preset-name"
        aria-pressed={selected}
        data-tooltip={name}
        onClick={onSelect}
      >
        <span>{name}</span>
        {previewing ? (
          <AudioLines
            size={16}
            aria-hidden="true"
            className="eq-preview-icon"
          />
        ) : (
          selected && (
            <Check size={16} aria-hidden="true" className="eq-preset-check" />
          )
        )}
      </button>
    </ItemMenu>
  );
}
