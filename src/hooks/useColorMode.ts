import { useLayoutEffect, useState, useSyncExternalStore } from "react";

export type ColorMode = "light" | "dark";

const storageKey = "color-mode";
const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

const systemMode = (): ColorMode => (systemDark.matches ? "dark" : "light");

const onSystemChange = (listener: () => void) => {
  systemDark.addEventListener("change", listener);
  return () => systemDark.removeEventListener("change", listener);
};

const savedMode = (): ColorMode | null => {
  const saved = localStorage.getItem(storageKey);
  return saved === "light" || saved === "dark" ? saved : null;
};

/**
 * Follows the system until the user picks the other mode. Going back to the system's mode
 * forgets the choice, so the app follows the system again.
 */
export function useColorMode() {
  const system = useSyncExternalStore(onSystemChange, systemMode);
  const [chosen, setChosen] = useState(savedMode);
  const mode = chosen ?? system;

  // Read by styles/_theme.scss
  useLayoutEffect(() => {
    if (chosen) document.documentElement.dataset.theme = chosen;
    else delete document.documentElement.dataset.theme;
  }, [chosen]);

  const toggle = () => {
    const next = mode === "dark" ? "light" : "dark";
    if (next === system) {
      localStorage.removeItem(storageKey);
      setChosen(null);
    } else {
      localStorage.setItem(storageKey, next);
      setChosen(next);
    }
  };

  return { mode, toggle };
}
