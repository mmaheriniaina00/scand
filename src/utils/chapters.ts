import type { Book } from "../api";

const chapterNumber = (chapter: string) => Number.parseFloat(chapter);

/**
 * Reads "1-20, 35, 40-" against the chapters that exist.
 * Returns null when the text is not understood.
 */
export function parseRange(text: string, chapters: string[]): Set<string> | null {
  const picked = new Set<string>();
  const parts = text.split(/[,;]/).map((part) => part.trim()).filter(Boolean);
  if (parts.length === 0) return null;
  for (const part of parts) {
    const match = /^(\d+(?:\.\d+)?)?\s*(-|à)?\s*(\d+(?:\.\d+)?)?$/.exec(part);
    if (!match || (!match[1] && !match[3])) return null;
    const isRange = Boolean(match[2]);
    const from = match[1] ? Number(match[1]) : Number.NEGATIVE_INFINITY;
    const to = isRange ? (match[3] ? Number(match[3]) : Number.POSITIVE_INFINITY) : from;
    for (const chapter of chapters) {
      const n = chapterNumber(chapter);
      if (n >= Math.min(from, to) && n <= Math.max(from, to)) picked.add(chapter);
    }
  }
  return picked;
}

/** Shows a selection as "1-20, 35", joining chapters that follow each other in the book. */
export function formatRange(selected: ReadonlySet<string>, chapters: string[]): string {
  const runs: string[] = [];
  let start: string | null = null;
  chapters.forEach((chapter, i) => {
    if (!selected.has(chapter)) return;
    start ??= chapter;
    const next = chapters[i + 1];
    if (next === undefined || !selected.has(next)) {
      runs.push(start === chapter ? chapter : `${start}-${chapter}`);
      start = null;
    }
  });
  return runs.join(", ");
}

export const isDone = (book: Book, chapter: string) => book.onDisk[chapter] === "done";

export const countDone = (book: Book) => book.chapters.filter((chapter) => isDone(book, chapter)).length;
