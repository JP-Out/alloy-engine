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
  refreshInventory,
  watchInventory,
} from "../../lib/ipc";
import { newestInventory } from "./model";

export function useHomeInventory() {
  const [snapshot, setSnapshot] = useState<InventorySnapshot | null>(null);
  const [error, setError] = useState<Text | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let current = true;
    function accept(value: InventorySnapshot) {
      if (!current) return;
      setSnapshot((previous) => newestInventory(previous, value));
      setError(null);
    }
    function fail(reason: unknown) {
      if (current)
        setError(
          errorText(reason, "Não foi possível carregar os dispositivos."),
        );
    }
    // The IPC registers the channel and obtains the initial snapshot under one lock.
    const watch = watchInventory(accept, fail);
    void watch.ready.then(accept, fail);
    return () => {
      current = false;
      watch.close();
    };
  }, [attempt]);

  function refresh() {
    if (error) {
      setError(null);
      setAttempt((previous) => previous + 1);
    }
    void refreshInventory().then(
      (value) => setSnapshot((previous) => newestInventory(previous, value)),
      (reason: unknown) => {
        setError(errorText(reason, "Não foi possível atualizar o inventário."));
        void loadInventory().then(
          (value) =>
            setSnapshot((previous) => newestInventory(previous, value)),
          () => {},
        );
      },
    );
  }

  return {
    snapshot,
    error,
    loading:
      !error &&
      (!snapshot ||
        snapshot.discovery === "initializing" ||
        snapshot.discovery === "searching"),
    refresh,
  };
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
