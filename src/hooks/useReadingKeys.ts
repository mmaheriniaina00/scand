import { useEffect, useRef } from "react";

type Action = "left" | "right" | "forward" | "back" | "first" | "last" | "menu" | "fullscreen" | "close";

const actions: Record<string, Action> = {
  ArrowLeft: "left",
  ArrowRight: "right",
  ArrowDown: "forward",
  PageDown: "forward",
  " ": "forward",
  ArrowUp: "back",
  PageUp: "back",
  Home: "first",
  End: "last",
  Enter: "menu",
  F11: "fullscreen",
  f: "fullscreen",
  Escape: "close",
};

/** The keyboard while reading, wherever the focus is. */
export function useReadingKeys(handlers: Record<Action, () => void>) {
  const latest = useRef(handlers);
  useEffect(() => {
    latest.current = handlers;
  });

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      const target = e.target as Element;
      // These keys already mean something there
      if (target.closest("select") && e.key !== "Escape") return;
      if (target.closest("button") && (e.key === " " || e.key === "Enter")) return;
      const action = e.key === " " && e.shiftKey ? "back" : actions[e.key];
      if (!action) return;
      e.preventDefault();
      latest.current[action]();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
}
