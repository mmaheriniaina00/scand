import type { OnDisk } from "../api";

/** What the running job says about a chapter. Wins over what is on disk. */
export interface Live {
  state: "queued" | "active" | "failed";
  /** 0 to 1 */
  progress: number;
  message?: string;
}

export type ChapterState = OnDisk | Live["state"] | "none";

export const stateNames: Record<ChapterState, string> = {
  none: "Pas téléchargé",
  partial: "Incomplet",
  queued: "En attente",
  active: "En cours",
  done: "Téléchargé",
  failed: "Échec",
};

export const chapterState = (disk: OnDisk | undefined, live: Live | undefined): ChapterState =>
  live?.state ?? disk ?? "none";

/** "en cours, 40 %": the state in words, for tooltips and screen readers. */
export function describeChapter(disk: OnDisk | undefined, live: Live | undefined): string {
  const name = stateNames[chapterState(disk, live)].toLowerCase();
  if (live?.state === "active") return `${name}, ${Math.round(live.progress * 100)} %`;
  if (live?.state === "failed") return `${name}. ${live.message ?? ""}`;
  return name;
}
