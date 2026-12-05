import { useEffect, useRef, useState } from "react";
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
  const language = snapshot?.settings.language;
  const controls = snapshot?.settings.windowControls;
  const close = snapshot?.settings.closeAction;

  useEffect(() => {
    let active = true;
    loadSettings()
      .then(
        (data) => {
          if (active) setSnapshot(data);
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
  }, [attempt]);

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
      setSnapshot(await operation(snapshot.revision));
      return true;
    } catch (reason) {
      if (isStaleRevision(reason)) {
        if (onConflict) onConflict();
        else setError(errorText(reason));
        try {
          setSnapshot(await loadSettings());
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
    change,
    write,
    updateAccess,
  };
}
