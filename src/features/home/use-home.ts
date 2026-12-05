import { useEffect, useState } from "react";
import { errorText, type Text } from "../../lib/i18n";
import type {
  HomeView,
  HomeViewPreference,
  InventorySnapshot,
} from "../../lib/contracts";
import {
  isStaleRevision,
  loadHomeView,
  loadInventory,
  saveHomeView,
} from "../../lib/ipc";

export function useHomeInventory() {
  const [snapshot, setSnapshot] = useState<InventorySnapshot | null>(null);
  const [error, setError] = useState<Text | null>(null);
  const [loading, setLoading] = useState(true);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let current = true;
    loadInventory()
      .then(
        (value) => {
          if (current) setSnapshot(value);
        },
        (reason: unknown) => {
          if (current)
            setError(
              errorText(reason, "Não foi possível carregar os dispositivos."),
            );
        },
      )
      .finally(() => {
        if (current) setLoading(false);
      });
    return () => {
      current = false;
    };
  }, [attempt]);

  function refresh() {
    setError(null);
    setLoading(true);
    setAttempt((previous) => previous + 1);
  }

  return { snapshot, error, loading, refresh };
}

export function useHomeViewPreference() {
  const [preference, setPreference] = useState<HomeViewPreference | null>(null);
  const [initializing, setInitializing] = useState(true);
  const [saving, setSaving] = useState(false);
  const [touched, setTouched] = useState(false);
  const [error, setError] = useState<Text | null>(null);

  useEffect(() => {
    let current = true;
    loadHomeView()
      .then(
        (value) => {
          if (current) setPreference(value);
        },
        (reason: unknown) => {
          if (current)
            setError(
              errorText(reason, "Não foi possível carregar a visualização."),
            );
        },
      )
      .finally(() => {
        if (current) setInitializing(false);
      });
    return () => {
      current = false;
    };
  }, []);

  async function change(next: HomeView) {
    if (initializing || saving || (touched && next === preference?.view))
      return;
    setSaving(true);
    setError(null);
    try {
      const current = preference ?? (await loadHomeView());
      const result = await saveHomeView({
        view: next,
        expectedRevision: current.revision,
      });
      setPreference(result);
      setTouched(true);
    } catch (reason) {
      if (isStaleRevision(reason)) {
        setError(errorText(reason));
        try {
          setPreference(await loadHomeView());
        } catch (refreshError) {
          setError(
            errorText(refreshError, "Não foi possível salvar a visualização."),
          );
        }
      } else {
        setError(errorText(reason, "Não foi possível salvar a visualização."));
      }
    } finally {
      setSaving(false);
    }
  }
  return {
    preference,
    touched,
    error,
    initializing,
    busy: initializing || saving,
    change,
  };
}
