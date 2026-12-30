import type { DeviceSnapshot } from "../../lib/contracts.ts";
import { bothLocales, type Text } from "../../lib/i18n.ts";
import type { Route } from "../navigation/routes.ts";
import { choices, settingsLabels } from "./options.ts";

/**
 * Pesquisa nas Configurações (REF-075). Cada linha é achada pelo rótulo, pelas
 * opções do seletor e por outras palavras para a mesma coisa, sempre em
 * português e em inglês, qualquer que seja o idioma exibido.
 */
interface Entry {
  label: Text;
  /** Outras palavras, em português e em inglês. */
  words: string;
  options?: Readonly<Record<string, Text>>;
}

type CategoryId =
  | "general"
  | "appearance"
  | "devices"
  | "keyboards"
  | "notifications"
  | "data"
  | "about";

/** Categorias na ordem da página, com as linhas de cada uma. */
export const catalog: readonly {
  id: CategoryId;
  label: Text;
  entries: readonly Entry[];
}[] = [
  {
    id: "general",
    label: "Geral",
    entries: [
      {
        label: settingsLabels.language,
        words: "língua tradução inglês português language translation",
        options: choices.language,
      },
      {
        label: settingsLabels.autostart,
        words:
          "inicialização ligar computador login abrir sozinho startup autostart boot",
      },
      {
        label: settingsLabels.startMinimized,
        words: "bandeja segundo plano escondido tray background hidden",
      },
      {
        label: settingsLabels.closeAction,
        words: "bandeja segundo plano sair tray background quit exit",
        options: choices.closeAction,
      },
      {
        label: settingsLabels.restoreView,
        words: "tela continuar onde parei last screen resume",
      },
    ],
  },
  {
    id: "appearance",
    label: "Aparência",
    entries: [
      {
        label: settingsLabels.theme,
        words:
          "modo escuro noturno claro cor aparência dark light mode night color colour",
        options: choices.theme,
      },
      {
        label: settingsLabels.defaultHomeView,
        words: "tela inicial start screen",
        options: choices.defaultHomeView,
      },
      {
        label: settingsLabels.animations,
        words:
          "movimento efeitos transições desempenho motion effects transitions performance",
      },
    ],
  },
  {
    id: "devices",
    label: "Dispositivos",
    entries: [
      {
        label: settingsLabels.detectDevices,
        words: "procurar encontrar conectar aparelho find device scan connect",
      },
      {
        label: settingsLabels.showDisconnected,
        words: "aparelho desligado offline ocultar hide turned off",
      },
      {
        label: settingsLabels.showUnsupported,
        words:
          "aparelho desconhecido incompatível unknown unsupported incompatible",
      },
      {
        label: settingsLabels.deviceOrder,
        words: "ordem organizar classificar aparelhos order sort arrange",
        options: choices.deviceOrder,
      },
    ],
  },
  {
    id: "keyboards",
    label: "Teclados",
    entries: [
      {
        label: settingsLabels.detectKeyboard,
        words: "teclado reconhecer keyboard recognize",
      },
      {
        label: settingsLabels.keyboardLayout,
        words: "idioma teclado keyboard language",
        options: choices.keyboardLayout,
      },
      {
        label: settingsLabels.keyboardFormat,
        words: "tamanho teclado keyboard size",
        options: choices.keyboardFormat,
      },
      {
        label: settingsLabels.animateRgb,
        words:
          "luz iluminação efeitos LED teclado light lighting effects keyboard",
      },
      {
        label: settingsLabels.previewRate,
        words:
          "animação FPS quadros desempenho CPU animation frame rate performance",
        options: choices.previewRate,
      },
    ],
  },
  {
    id: "notifications",
    label: "Notificações",
    entries: [
      {
        label: settingsLabels.alertBattery,
        words: "aviso alerta carga pilha alert warning charge",
      },
      {
        label: settingsLabels.batteryThreshold,
        words:
          "bateria porcentagem nível mínimo battery percentage minimum level",
      },
      {
        label: settingsLabels.alertConnection,
        words: "aviso alerta conectar desligar alert",
      },
      {
        label: settingsLabels.alertCommunication,
        words: "aviso alerta falha problema alert failure problem",
      },
    ],
  },
  {
    id: "data",
    label: "Dados e diagnóstico",
    entries: [
      {
        label: "Exportar configurações",
        words:
          "backup cópia segurança salvar arquivo migrar save file transfer",
      },
      {
        label: "Importar configurações",
        words:
          "backup cópia segurança carregar arquivo migrar load file transfer",
      },
      {
        label: "Registros do aplicativo",
        words: "log diagnóstico erro suporte diagnostics error support",
      },
      {
        label: "Exportar registros",
        words: "log diagnóstico erro suporte diagnostics error support",
      },
      {
        label: "Restaurar padrões",
        words: "redefinir resetar limpar original reset default clear",
      },
    ],
  },
  {
    id: "about",
    label: "Sobre",
    entries: [
      { label: "Versão do Alloy Engine", words: "atualização update" },
      {
        label: "Atualizações",
        words: "atualizar versão nova novidades update upgrade new version",
      },
      {
        label: "Baixar atualizações automaticamente",
        words: "atualizar versão nova baixar update download automatic",
      },
      { label: "Ambiente de execução", words: "sistema system Linux" },
      { label: "Licença", words: "" },
      { label: "Repositório", words: "GitHub código source code" },
      { label: "Créditos", words: "fonte ícones font icons" },
    ],
  },
];

type KnownModel = Extract<Route, { kind: "device" }>["model"];

const editEntry: Entry = {
  label: "Editar dispositivo",
  words:
    "nome renomear apelido imagem foto aparência name rename picture photo image",
};
const batteryEntry: Entry = {
  label: "Notificações de bateria",
  words: "aviso alerta carga limiar alert warning charge threshold",
};

/** O que se ajusta nas Configurações de cada aparelho. */
const deviceEntries: Readonly<Record<KnownModel, readonly Entry[]>> = {
  astro_a50_gen4_pc_xbox: [
    editEntry,
    {
      label: "Volume dos alertas",
      words: "aviso som bipe headset sound beep",
    },
    batteryEntry,
  ],
  redragon_vata_pro_abnt2: [
    editEntry,
    {
      label: "Representação do teclado",
      words: "desenho personalizar drawing customize",
    },
    {
      label: "Layout",
      words: "idioma teclado keyboard language",
      options: choices.keyboardLayout,
    },
    {
      label: "Formato",
      words: "tamanho teclado keyboard size",
      options: choices.keyboardFormat,
    },
    {
      label: "Destacar teclas pressionadas",
      words: "acender digitar light typing",
    },
  ],
  logitech_superlight2_dex: [editEntry, batteryEntry],
};

/** Ligações que não ajudam a achar nada; "modo do tema" vale "modo tema". */
const fillers = new Set(
  "a o as os e de do da dos das em no na com para por um uma the of to in on and for with an".split(
    " ",
  ),
);

/** Palavras sem acento, em minúsculas. */
function split(text: string) {
  return text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
}

function terms(query: string) {
  const words = split(query);
  const useful = words.filter((word) => !fillers.has(word));
  return useful.length ? useful : words;
}

/** Cada termo digitado precisa começar alguma palavra. */
function covers(words: readonly string[], query: readonly string[]) {
  return query.every((term) => words.some((word) => word.startsWith(term)));
}

const labelWords = (label: Text) => bothLocales(label).flatMap(split);

function entryWords({ label, words, options = {} }: Entry) {
  return [
    ...labelWords(label),
    ...split(words),
    ...Object.values(options).flatMap(labelWords),
  ];
}

export interface SearchResult {
  /** Linhas achadas por categoria, na ordem do catálogo. */
  counts: readonly number[];
  labels: ReadonlySet<Text>;
  devices: readonly { device: DeviceSnapshot; label: Text }[];
  total: number;
}

/**
 * Procura nas Configurações e nas de cada aparelho. O nome de uma categoria
 * traz todas as linhas dela, e o de um aparelho, todas as dele. Nula quando não
 * há nada digitado: a página aparece inteira.
 */
export function searchSettings(
  query: string,
  devices: readonly DeviceSnapshot[],
): SearchResult | null {
  const wanted = terms(query);
  if (!wanted.length) return query.trim() ? nothing : null;
  const labels = new Set<Text>();
  const counts = catalog.map((category) => {
    const whole = covers(labelWords(category.label), wanted);
    const found = category.entries.filter(
      (entry) => whole || covers(entryWords(entry), wanted),
    );
    for (const { label } of found) labels.add(label);
    return found.length;
  });
  const found = devices.flatMap((device) =>
    device.model === "unknown"
      ? []
      : deviceEntries[device.model]
          .filter((entry) =>
            covers(
              [...split(device.displayName), ...entryWords(entry)],
              wanted,
            ),
          )
          .map(({ label }) => ({ device, label })),
  );
  return { counts, labels, devices: found, total: labels.size + found.length };
}

const nothing: SearchResult = {
  counts: catalog.map(() => 0),
  labels: new Set(),
  devices: [],
  total: 0,
};
