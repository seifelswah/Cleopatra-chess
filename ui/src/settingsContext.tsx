import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { api, type AppSettings } from "./api";

export const THEMES = [
  { key: "cleopatra-green", label: "Cleopatra", accent: "#81b64c", bg: "#191919" },
  { key: "midnight-blue", label: "Midnight", accent: "#5b9bd5", bg: "#12161d" },
  { key: "terracotta", label: "Terracotta", accent: "#e07a5f", bg: "#1d1915" },
  { key: "amethyst", label: "Amethyst", accent: "#a78bfa", bg: "#18141f" },
  { key: "graphite-teal", label: "Graphite", accent: "#4fd1c5", bg: "#171b1b" },
  { key: "daylight", label: "Daylight", accent: "#5b8c2a", bg: "#f4f1e8" },
] as const;

export const BOARD_THEMES = [
  { key: "auto", label: "Auto", light: "#ebecd0", dark: "#739552" },
  { key: "classic", label: "Classic", light: "#ebecd0", dark: "#739552" },
  { key: "walnut", label: "Walnut", light: "#f0d9b5", dark: "#b58863" },
  { key: "slate", label: "Slate", light: "#dee3e6", dark: "#8ca2ad" },
  { key: "ocean", label: "Ocean", light: "#dce9f0", dark: "#4e7a95" },
  { key: "rose", label: "Rose", light: "#f2dfe3", dark: "#a36472" },
] as const;

const FALLBACK: AppSettings = {
  username: "Player",
  theme: "cleopatra-green",
  boardTheme: "auto",
  showCoordinates: true,
  highlightLegal: true,
  showLastMove: true,
  sound: true,
  lichessUsername: "",
  chesscomUsername: "",
};

interface SettingsContextValue {
  settings: AppSettings;
  ready: boolean;
  update: (patch: Partial<AppSettings>) => void;
  reload: () => Promise<void>;
}

const SettingsContext = createContext<SettingsContextValue | null>(null);

function applyLook(settings: AppSettings) {
  const root = document.documentElement;
  root.dataset.theme = settings.theme;
  root.dataset.board = settings.boardTheme;
}

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<AppSettings>(FALLBACK);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api
      .appSettings()
      .then((loaded) => {
        if (!cancelled) setSettings(loaded);
      })
      .catch(() => {
        // The UI can run without the shell during design review; keep defaults.
      })
      .finally(() => {
        if (!cancelled) setReady(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    applyLook(settings);
  }, [settings]);

  const reload = useCallback(async () => {
    try {
      setSettings(await api.appSettings());
    } catch {
      // Keep the current values when the shell is unavailable.
    }
  }, []);

  const update = useCallback((patch: Partial<AppSettings>) => {
    setSettings((current) => {
      const next = { ...current, ...patch };
      applyLook(next);
      api
        .saveAppSettings(next)
        .then((saved) => setSettings(saved))
        .catch(() => {
          // Keep the optimistic value; the next successful save reconciles it.
        });
      return next;
    });
  }, []);

  const value = useMemo(
    () => ({ settings, ready, update, reload }),
    [settings, ready, update, reload],
  );

  return (
    <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>
  );
}

export function useSettings(): SettingsContextValue {
  const value = useContext(SettingsContext);
  if (!value) throw new Error("useSettings must be used inside SettingsProvider");
  return value;
}
