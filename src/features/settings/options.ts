import type {
  AutostartSupport,
  GlobalSettings,
  WindowDecoration,
} from "../../lib/contracts";
import type { Text } from "../../lib/i18n";

export const choices = {
  language: {
    system: "Idioma do sistema",
    portuguese: "Português",
    english: "English",
  },
  closeAction: { quit: "Encerrar", tray: "Minimizar para a bandeja" },
  theme: { system: "Acompanhar o sistema", light: "Claro", dark: "Escuro" },
  defaultHomeView: { grid: "Grade", list: "Lista" },
  windowControls: {
    automatic: "Automático",
    always_show: "Sempre exibir",
    hide: "Ocultar",
  },
  deviceOrder: {
    name_asc: "Nome (A–Z)",
    name_desc: "Nome (Z–A)",
    category: "Categoria",
    last_access: "Último acesso",
    custom: "Ordem personalizada",
  },
  keyboardLayout: { abnt2: "ABNT2", ansi: "ANSI", iso: "ISO" },
  keyboardFormat: {
    full_size: "Full Size",
    tkl: "TKL",
    percent75: "75%",
    percent65: "65%",
    percent60: "60%",
  },
  previewRate: { economy: "Econômica", balanced: "Equilibrada", high: "Alta" },
} as const;

/** O que a janela mostra de fato, ou por que a opção não teve efeito (REF-023). */
export const decorationDetails: Record<WindowDecoration, Text> = {
  system: "A decoração padrão da plataforma está em uso.",
  compositor: "O compositor gerencia a janela.",
  titlebar:
    "O Alloy mostra a própria barra de título, porque o compositor não desenha uma.",
  unconfirmed:
    "O Alloy pediu a barra de título, mas não reconhece esta sessão e ela pode não aparecer.",
  kept: "Sem efeito nesta sessão: a decoração padrão foi mantida, porque pode não haver outro modo de fechar a janela.",
  failed: "O sistema recusou a mudança. A decoração padrão foi mantida.",
};

/** O que ainda falta com o início automático ligado (REF-069). A linha do
 * Hyprland só aparece quando ele não lê a pasta de início automático. */
export const autostartDetails: Partial<Record<AutostartSupport, Text>> = {
  hyprland: "Cole a linha na configuração do Hyprland para concluir.",
  unconfirmed: "Esta sessão pode não abrir o Alloy sozinha.",
};

export const autostartFailure: Text =
  "Não foi possível alterar o início automático.";

export const settingsLabels: Record<keyof GlobalSettings, Text> = {
  language: "Idioma",
  autostart: "Iniciar com o sistema",
  startMinimized: "Iniciar minimizado",
  closeAction: "Ao fechar a janela",
  restoreView: "Restaurar última visualização",
  theme: "Tema",
  defaultHomeView: "Visualização padrão da Home",
  animations: "Animações da interface",
  windowControls: "Controles de janela",
  detectDevices: "Detecção automática",
  showDisconnected: "Exibir desconectados",
  showUnsupported: "Exibir identificados sem suporte",
  deviceOrder: "Ordenação dos dispositivos",
  detectKeyboard: "Detectar layout e formato",
  keyboardLayout: "Layout padrão",
  keyboardFormat: "Formato padrão",
  animateRgb: "Animações da prévia RGB",
  previewRate: "Fluidez da prévia",
  alertBattery: "Notificar bateria baixa",
  batteryThreshold: "Limiar padrão",
  alertConnection: "Conexão e desconexão",
  alertCommunication: "Erros de comunicação",
};
