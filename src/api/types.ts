/** What the Rust side sends and expects. Mirrors `src-tauri/src/` by hand. */

export type Site = "anime-sama" | "scan-vf" | "sushi-scan";
/** What the numbers of a book count. */
export type Unit = "chapter" | "volume";
export type Reader =
  | "kobo-nia"
  | "kobo-clara"
  | "kobo-libra"
  | "kobo-elipsa"
  | "kobo-sage"
  | "kindle"
  | "kindle-paperwhite11"
  | "kindle-paperwhite12"
  | "kindle-scribe";
export type OnDisk = "partial" | "done";

export interface Book {
  url: string;
  site: Site;
  unit: Unit;
  title: string;
  chapters: string[];
  onDisk: Record<string, OnDisk>;
  /** Where the user stopped reading. */
  reading: Reading | null;
}

export interface Reading {
  chapter: string;
  /** Starts at 1. */
  page: number;
}

export interface Settings {
  /** The one the search asks. */
  site: Site;
  outputDir: string;
  createCbz: boolean;
  singleCbz: boolean;
  deleteImagesAfterCbz: boolean;
  reader: Reader;
  openFolderWhenDone: boolean;
}

export type DownloadEvent =
  | { type: "chapter-started"; chapter: string }
  | { type: "pages"; chapter: string; done: number; total: number }
  | { type: "chapter-done"; chapter: string }
  | { type: "chapter-failed"; chapter: string; message: string; partial: boolean }
  | { type: "bundling" }
  | { type: "finished"; cancelled: boolean; error: string | null };

export interface Library {
  settings: Settings;
  books: Book[];
}

/** A manga found by a search. */
export interface Hit {
  site: Site;
  /** What `listVersions` takes. */
  url: string;
  title: string;
}

/** One of the scans a site has for the same manga, such as colour or black and white. */
export interface Version {
  name: string;
  /** What `addBook` takes. */
  url: string;
}

export interface Added {
  book: Book;
  /** Chapter named in the pasted link, if the site has it. */
  chapter: string | null;
}
