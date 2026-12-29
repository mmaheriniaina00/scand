import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

export type Site = "anime-sama" | "scan-vf" | "lel-scan";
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
  title: string;
  chapters: string[];
  onDisk: Record<string, OnDisk>;
}

export interface Settings {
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

export const siteNames: Record<Site, string> = {
  "anime-sama": "anime-sama",
  "scan-vf": "scan-vf.net",
  "lel-scan": "lelscan.net",
};

export const readerNames: Record<"Kobo" | "Kindle", [Reader, string][]> = {
  Kobo: [
    ["kobo-nia", "Kobo Nia"],
    ["kobo-clara", "Kobo Clara"],
    ["kobo-libra", "Kobo Libra"],
    ["kobo-elipsa", "Kobo Elipsa"],
    ["kobo-sage", "Kobo Sage, Forma"],
  ],
  Kindle: [
    ["kindle", "Kindle (2022, 2024), Paperwhite 3 et 4"],
    ["kindle-paperwhite11", "Kindle Paperwhite (2021)"],
    ["kindle-paperwhite12", "Kindle Paperwhite (2024), Colorsoft, Oasis"],
    ["kindle-scribe", "Kindle Scribe"],
  ],
};

export const loadLibrary = () => invoke<{ settings: Settings; books: Book[] }>("load_library");
export const addBook = (url: string) => invoke<{ book: Book; chapter: string | null }>("add_book", { url });
export const removeBook = (url: string) => invoke<void>("remove_book", { url });
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });
export const startDownload = (url: string, chapters: string[]) => invoke<void>("start_download", { url, chapters });
export const cancelDownload = () => invoke<void>("cancel_download");
export const openBookFolder = (url: string) => invoke<void>("open_book_folder", { url });
export const onDownload = (handler: (event: DownloadEvent) => void) =>
  listen<DownloadEvent>("download", ({ payload }) => handler(payload));
export const pickFolder = (defaultPath: string) => open({ directory: true, defaultPath });
