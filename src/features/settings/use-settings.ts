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
  const writing = useRef(false);
  // Quantas respostas já foram aceitas; uma releitura mais antiga é descartada.
  const applied = useRef(0);
  const queued = useRef(false);
  const language = snapshot?.settings.language;
  const controls = snapshot?.settings.windowControls;
  const close = snapshot?.settings.closeAction;

  const accept = useCallback((data: SettingsSnapshot) => {
    applied.current += 1;
    setSnapshot(data);
  }, []);

  /**
   * Relê em segundo plano, sem estado de carregamento. O backend projeta as
   * preferências por modelo no ID de sessão de cada unidade (REF-020); quando
   * o inventário muda, a projeção precisa acompanhar. Durante uma gravação, a
   * releitura espera o fim dela; uma resposta que chegue depois de outra mais
   * nova é descartada.
   */
  const refresh = useCallback(() => {
    if (writing.current) {
      queued.current = true;
      return;
    }
    const seen = applied.current;
    loadSettings().then(
      (data) => {
        if (writing.current) queued.current = true;
        else if (applied.current === seen) accept(data);
      },
      () => {},
    );
  }, [accept]);

  useEffect(() => {
    let active = true;
    loadSettings()
      .then(
        (data) => {
          if (active) accept(data);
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
    if (!language || !controls || !close) return;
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
  }, [language, controls, close]);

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
      setPending(false);
      if (queued.current) {
        queued.current = false;
        refresh();
      }
    }
  }

  function change(patch: Partial<GlobalSettings>) {
    return write((expectedRevision) =>
      updateSettings({ patch, expectedRevision }),
    );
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
