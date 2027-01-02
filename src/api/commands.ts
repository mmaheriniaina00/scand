import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import type { Added, DownloadEvent, Hit, Library, Reading, Settings, Site, Version } from "./types";

export const loadLibrary = () => invoke<Library>("load_library");
export const search = (site: Site, query: string) => invoke<Hit[]>("search", { site, query });
export const listVersions = (url: string) => invoke<Version[]>("list_versions", { url });
/** What the manga of a search result or a book is about. One paragraph per line, null when its site does not say. */
export const loadSummary = (url: string) => invoke<string | null>("load_summary", { url });
/** Address of a cover for an `<img>`, from the URL of a book or of a search result. It is cut to the shape of a book unless `whole`. */
export const coverUrl = (url: string, width: number, whole: boolean) =>
  `${convertFileSrc(url, "cover")}?width=${width}${whole ? "&whole" : ""}`;
export const addBook = (url: string) => invoke<Added>("add_book", { url });
export const removeBook = (url: string) => invoke<void>("remove_book", { url });
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });
export const startDownload = (url: string, chapters: string[]) => invoke<void>("start_download", { url, chapters });
export const cancelDownload = () => invoke<void>("cancel_download");
/** Resolves to the number of pages, once `pageUrl` can be used for this chapter. */
export const openChapter = (url: string, chapter: string) => invoke<number>("open_chapter", { url, chapter });
/** Address of a page for an `<img>`, made as large as these pixels allow. `page` starts at 1. */
export const pageUrl = (url: string, chapter: string, page: number, size: { width: number; height: number }) =>
  `${convertFileSrc(url, "page")}?chapter=${chapter}&page=${page}&width=${size.width}&height=${size.height}`;
export const saveReading = (url: string, reading: Reading) => invoke<void>("save_reading", { url, reading });
export const setFullscreen = (fullscreen: boolean) => getCurrentWindow().setFullscreen(fullscreen);
export const openBookFolder = (url: string) => invoke<void>("open_book_folder", { url });
export const onDownload = (handler: (event: DownloadEvent) => void) =>
  listen<DownloadEvent>("download", ({ payload }) => handler(payload));
export const pickFolder = (defaultPath: string) => open({ directory: true, defaultPath });
