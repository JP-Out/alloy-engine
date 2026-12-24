import { useCallback, useEffect, useRef, useState } from "react";
import type {
  DesktopInfo,
  GlobalSettings,
  LocalDevicePreference,
  SettingsSnapshot,
} from "../../lib/contracts";
import { errorText, type Text } from "../../lib/i18n";
import {
  isStaleRevision,
  loadDesktopInfo,
  loadSettings,
  updateSettings,
} from "../../lib/ipc";

export function useSettings() {
  const [snapshot, setSnapshot] = useState<SettingsSnapshot | null>(null);
  const [desktop, setDesktop] = useState<DesktopInfo | null>(null);
  const [pending, setPending] = useState(true);
  const [error, setError] = useState<Text | null>(null);
  const [attempt, setAttempt] = useState(0);
  // Relê o estado da sessão depois de mexer no início automático (REF-069).
  const [registered, setRegistered] = useState(0);
  const writing = useRef(false);
  // Ordem de disparo das leituras e da última resposta aceita: uma resposta
  // disparada antes da que já está na tela é descartada (REF-020).
  const dispatched = useRef(0);
  const accepted = useRef(0);
  // Termina quando não há gravação em andamento.
  const written = useRef<Promise<void>>(Promise.resolve());
  const language = snapshot?.settings.language;
  const theme = snapshot?.settings.theme;
  const controls = snapshot?.settings.windowControls;
  const close = snapshot?.settings.closeAction;
  const autostart = snapshot?.settings.autostart;

  /** Aceita a resposta da leitura `order`; sem ordem, conta como a mais nova. */
  const accept = useCallback(
    (data: SettingsSnapshot, order = ++dispatched.current) => {
      if (order < accepted.current) return;
      accepted.current = order;
      setSnapshot(data);
    },
    [],
  );

  /**
   * Relê em segundo plano, sem estado de carregamento. O backend projeta as
   * preferências por modelo no ID de sessão de cada unidade (REF-020); quando
   * o inventário muda, a projeção precisa acompanhar. A releitura espera a
   * gravação em andamento e repete a leitura se outra começar no meio; só a
   * resposta disparada por último prevalece. Resolve `false` se a leitura
   * falhar, para quem chamou poder tentar de novo.
   */
  const refresh = useCallback(async () => {
    for (;;) {
      await written.current;
      const order = ++dispatched.current;
      let data: SettingsSnapshot;
      try {
        data = await loadSettings();
      } catch {
        return false;
      }
      if (writing.current) continue;
      accept(data, order);
      return true;
    }
  }, [accept]);

  useEffect(() => {
    let active = true;
    const order = ++dispatched.current;
    loadSettings()
      .then(
        (data) => {
          if (active) accept(data, order);
        },
        (reason: unknown) => {
          if (active) setError(errorText(reason));
        },
      )
      .finally(() => {
        if (active) setPending(false);
      });
    return () => {
      active = false;
    };
  }, [attempt, accept]);

  useEffect(() => {
    if (!language || !theme || !controls || !close) return;
    let active = true;
    const refresh = () => {
      loadDesktopInfo().then(
        (info) => {
          if (active) setDesktop(info);
        },
        () => {
          if (active) setDesktop(null);
        },
      );
    };
    refresh();
    window.addEventListener("focus", refresh);
    return () => {
      active = false;
      window.removeEventListener("focus", refresh);
    };
  }, [language, theme, controls, close, autostart, registered]);

  function reload() {
    setError(null);
    setPending(true);
    setAttempt((value) => value + 1);
  }

  async function write(
    operation: (revision: number) => Promise<SettingsSnapshot>,
    onConflict?: () => void,
  ) {
    if (!snapshot || writing.current) return false;
    writing.current = true;
    let finish = () => {};
    written.current = new Promise((resolve) => {
      finish = resolve;
    });
    setPending(true);
    setError(null);
    try {
      accept(await operation(snapshot.revision));
      return true;
    } catch (reason) {
      if (isStaleRevision(reason)) {
        if (onConflict) onConflict();
        else setError(errorText(reason));
        try {
          accept(await loadSettings());
        } catch (refreshError) {
          setError(errorText(refreshError));
        }
      } else {
        setError(errorText(reason));
      }
      return false;
    } finally {
      writing.current = false;
      finish();
      setPending(false);
    }
  }

  async function change(patch: Partial<GlobalSettings>) {
    const saved = await write((expectedRevision) =>
      updateSettings({ patch, expectedRevision }),
    );
    // O registro pode mudar sem a preferência mudar: o ambiente gráfico também
    // o desliga.
    if ("autostart" in patch) setRegistered((value) => value + 1);
    return saved;
  }

  function updateAccess(devices: LocalDevicePreference[]) {
    setSnapshot((previous) => {
      if (!previous) return previous;
      // Access does not change the preference revision or overwrite a confirmed alias.
      const access = new Map(devices.map((device) => [device.id, device]));
      return {
        ...previous,
        devices: [
          ...previous.devices.map((device) => ({
            ...device,
            lastAccess: access.get(device.id)?.lastAccess ?? device.lastAccess,
          })),
          ...devices.filter(
            (device) => !previous.devices.some(({ id }) => id === device.id),
          ),
        ],
      };
    });
  }

  return {
    snapshot,
    desktop,
    pending,
    error,
    reload,
    refresh,
    change,
    write,
    updateAccess,
  };
}
