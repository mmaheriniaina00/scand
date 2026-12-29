import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type { Added, DownloadEvent, Library, Settings } from "./types";

export const loadLibrary = () => invoke<Library>("load_library");
export const addBook = (url: string) => invoke<Added>("add_book", { url });
export const removeBook = (url: string) => invoke<void>("remove_book", { url });
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });
export const startDownload = (url: string, chapters: string[]) => invoke<void>("start_download", { url, chapters });
export const cancelDownload = () => invoke<void>("cancel_download");
export const openBookFolder = (url: string) => invoke<void>("open_book_folder", { url });
export const onDownload = (handler: (event: DownloadEvent) => void) =>
  listen<DownloadEvent>("download", ({ payload }) => handler(payload));
export const pickFolder = (defaultPath: string) => open({ directory: true, defaultPath });
