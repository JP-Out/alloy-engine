import {
  useEffect,
  useLayoutEffect,
  useState,
  useSyncExternalStore,
} from "react";
import { Header } from "./components/header";
import { Simulation } from "./components/simulation";
import type { Theme, ThemePreference } from "./lib/contracts";
import {
  describeError,
  isStaleRevision,
  loadTheme,
  saveTheme,
} from "./lib/ipc";

const systemLight = "(prefers-color-scheme: light)";
function subscribeSystemTheme(onChange: () => void) {
  const query = window.matchMedia(systemLight);
  query.addEventListener("change", onChange);
  return () => query.removeEventListener("change", onChange);
}
function isSystemLight() {
  return window.matchMedia(systemLight).matches;
}

export function App() {
  const [preference, setPreference] = useState<ThemePreference | null>(null);
  const [pending, setPending] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const light = useSyncExternalStore(subscribeSystemTheme, isSystemLight);
  const theme = preference?.theme ?? "system";
  const effectiveTheme =
    theme === "system" ? (light ? "light" : "dark") : theme;

  useLayoutEffect(() => {
    document.documentElement.dataset.theme = effectiveTheme;
  }, [effectiveTheme]);

  useEffect(() => {
    let current = true;
    loadTheme()
      .then(
        (value) => {
          if (current) setPreference(value);
        },
        (reason: unknown) => {
          if (current)
            setError(
              describeError(reason, "Não foi possível carregar o tema."),
            );
        },
      )
      .finally(() => {
        if (current) setPending(false);
      });
    return () => {
      current = false;
    };
  }, []);

  async function changeTheme(next: Theme) {
    if (pending || next === preference?.theme) return;
    setPending(true);
    setError(null);

    try {
      const current = preference ?? (await loadTheme());
      setPreference(
        await saveTheme({ theme: next, expectedRevision: current.revision }),
      );
    } catch (reason) {
      setError(describeError(reason, "Não foi possível salvar o tema."));
      if (isStaleRevision(reason)) {
        try {
          setPreference(await loadTheme());
        } catch (refreshError) {
          setError(
            describeError(refreshError, "Não foi possível recarregar o tema."),
          );
        }
      }
    } finally {
      setPending(false);
    }
  }

  return (
    <div className="flex min-h-dvh flex-col bg-background text-foreground">
      <Header
        theme={theme}
        effectiveTheme={effectiveTheme}
        pending={pending}
        onTheme={changeTheme}
      />
      <main className="grow px-4 py-8 sm:px-8 lg:p-12">
        {error && (
          <p role="alert" className="mx-auto mb-4 w-full max-w-4xl text-error">
            {error}
          </p>
        )}
        <Simulation />
      </main>
    </div>
  );
}
