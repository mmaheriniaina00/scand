import { type Book, type DownloadEvent, type Unit, unitNames } from "../api";
import type { Live } from "./chapterState";
import { capitalize, plural } from "./text";

export interface Job {
  url: string;
  unit: Unit;
  title: string;
  chapters: string[];
  live: Record<string, Live>;
  /** The CBZ of the whole book is being written. */
  bundling: boolean;
  finished: "no" | "done" | "cancelled";
  error: string | null;
}

export const newJob = (book: Book, chapters: string[]): Job => ({
  url: book.url,
  unit: book.unit,
  title: book.title,
  chapters,
  live: Object.fromEntries(chapters.map((c) => [c, { state: "queued", progress: 0 }])),
  bundling: false,
  finished: "no",
  error: null,
});

export const isRunning = (job: Job | null) => job?.finished === "no";

const failures = (job: Job) => Object.entries(job.live).filter(([, live]) => live.state === "failed");

/** Folds one event from the Rust side into the job. */
export function advance(job: Job, event: DownloadEvent): Job {
  if (event.type === "finished") {
    return {
      ...job,
      live: Object.fromEntries(failures(job)),
      bundling: false,
      finished: event.cancelled ? "cancelled" : "done",
      error: event.error,
    };
  }
  if (event.type === "bundling") return { ...job, bundling: true };
  const live = { ...job.live };
  switch (event.type) {
    case "chapter-started":
      live[event.chapter] = { state: "active", progress: 0 };
      break;
    case "pages":
      live[event.chapter] = { state: "active", progress: event.done / event.total };
      break;
    case "chapter-done":
      delete live[event.chapter];
      break;
    case "chapter-failed":
      live[event.chapter] = { state: "failed", progress: 0, message: event.message };
  }
  return { ...job, live };
}

export interface JobSummary {
  /** One sentence on where the job is. */
  status: string;
  /** 0 to 1 */
  progress: number;
  failed: { chapter: string; message: string }[];
}

export function summarise(job: Job): JobSummary {
  const entries = Object.entries(job.live);
  const failed = failures(job).map(([chapter, live]) => ({ chapter, message: live.message ?? "" }));
  const active = entries.find(([, live]) => live.state === "active");
  const waiting = entries.filter(([, live]) => live.state === "queued").length;
  const total = job.chapters.length;
  const settled = total - waiting - (active ? 1 : 0);
  const saved = total - failed.length;
  const unit = unitNames[job.unit];

  let status: string;
  if (job.finished === "cancelled") {
    status = "Téléchargement arrêté. Les images déjà reçues seront réutilisées.";
  } else if (job.finished === "done") {
    status = `${plural(saved, unit)} sur ${total} enregistré${saved > 1 ? "s" : ""}.`;
  } else if (job.bundling) {
    status = `Regroupement des ${unit}s dans un seul CBZ…`;
  } else {
    status = active ? `${capitalize(unit)} ${active[0]}, ${settled + 1} sur ${total}` : "Préparation…";
  }

  return {
    status,
    progress: job.bundling ? 1 : (settled + (active?.[1].progress ?? 0)) / total,
    failed,
  };
}
