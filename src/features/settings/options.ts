import type { AutostartSupport, GlobalSettings } from "../../lib/contracts";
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

/** O que ainda falta com o início automático ligado (REF-069). A linha do
 * Hyprland só aparece quando ele não lê a pasta de início automático. */
export const autostartDetails: Partial<Record<AutostartSupport, Text>> = {
  hyprland: "Cole a linha na configuração do Hyprland para concluir.",
  unconfirmed: "Esta sessão pode não abrir o Alloy sozinha.",
};

export const autostartFailure: Text =
  "Não foi possível alterar o início automático.";

/** `windowControls` só existe para manter legíveis o banco e os arquivos
 * exportados: não tem controle na tela nem efeito na janela (REF-073). */
export type VisibleSetting = Exclude<keyof GlobalSettings, "windowControls">;

export const settingsLabels: Record<VisibleSetting, Text> = {
  language: "Idioma",
  autostart: "Iniciar com o sistema",
  startMinimized: "Iniciar minimizado",
  closeAction: "Ao fechar a janela",
  restoreView: "Restaurar última visualização",
  theme: "Tema",
  defaultHomeView: "Visualização padrão da Home",
  animations: "Animações da interface",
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
