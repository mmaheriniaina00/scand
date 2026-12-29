import type { Book, Reading } from "../api";

const chapterNumber = (chapter: string) => Number.parseFloat(chapter);

/** The chapters between two numbers, both included. A missing end leaves that side open. */
export function chaptersBetween(from: number | null, to: number | null, chapters: string[]): Set<string> {
  const start = from ?? Number.NEGATIVE_INFINITY;
  const end = to ?? Number.POSITIVE_INFINITY;
  return new Set(
    chapters.filter((chapter) => {
      const n = chapterNumber(chapter);
      return n >= Math.min(start, end) && n <= Math.max(start, end);
    }),
  );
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

export interface ChapterGroup {
  /** Position in the book of the first chapter of the group. */
  start: number;
  chapters: string[];
}

const GROUP_SIZE = 50;

/** Cuts the book by number: 1 to 50, 51 to 100, and so on. */
export function groupChapters(chapters: string[]): ChapterGroup[] {
  const groups: ChapterGroup[] = [];
  let current: number | null = null;
  chapters.forEach((chapter, index) => {
    // 50.5 stays with 50, and 0 with 1
    const block = Math.floor((Math.max(Math.floor(chapterNumber(chapter)), 1) - 1) / GROUP_SIZE);
    if (block !== current) groups.push({ start: index, chapters: [] });
    current = block;
    groups.at(-1)!.chapters.push(chapter);
  });
  return groups;
}

export const isDone = (book: Book, chapter: string) => book.onDisk[chapter] === "done";

export const countDone = (book: Book) => book.chapters.filter((chapter) => isDone(book, chapter)).length;

/** Position of the first chapter after the last downloaded one, 0 when there is none. */
export const resumeIndex = (book: Book) => book.chapters.findLastIndex((chapter) => isDone(book, chapter)) + 1;

/**
 * Where to start reading: the chapter selected, when there is only one, else where the user
 * stopped, else the first downloaded chapter.
 */
export function readingStart(book: Book, selected: ReadonlySet<string>): Reading | null {
  const [only] = selected;
  if (selected.size === 1 && isDone(book, only!)) return { chapter: only!, page: 1 };
  if (book.reading && isDone(book, book.reading.chapter)) return book.reading;
  const first = book.chapters.find((chapter) => isDone(book, chapter));
  return first === undefined ? null : { chapter: first, page: 1 };
}

export interface QuickPick {
  label: string;
  chapters: string[];
}

const LATEST = 10;

/** The selections worth one click for this book. */
export function quickPicks(book: Book): QuickPick[] {
  const { chapters } = book;
  const missing = chapters.filter((chapter) => !isDone(book, chapter));
  const resume = resumeIndex(book);
  const next = resume > 0 ? chapters.slice(resume) : [];

  const picks: QuickPick[] = [{ label: "Tous", chapters }];
  if (missing.length > 0 && missing.length < chapters.length) picks.push({ label: "Manquants", chapters: missing });
  if (next.length > 0 && next.length < missing.length) picks.push({ label: "La suite", chapters: next });
  if (chapters.length > LATEST) picks.push({ label: "Derniers", chapters: chapters.slice(-LATEST) });
  return picks;
}
