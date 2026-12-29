import { useCallback, useState } from "react";
import * as api from "../api";
import type { Book, Reading, Settings } from "../api";

/** Books and settings, as the Rust side last gave them. Every action rejects with a message to show. */
export function useLibrary() {
  const [books, setBooks] = useState<Book[]>([]);
  const [settings, setSettings] = useState<Settings | null>(null);

  const reload = useCallback(async () => {
    const library = await api.loadLibrary();
    setBooks(library.books);
    setSettings(library.settings);
  }, []);

  /** Adds the book, or refreshes its chapters when it is already there. */
  const add = useCallback(async (url: string) => {
    const added = await api.addBook(url);
    setBooks((all) =>
      all.some((b) => b.url === added.book.url)
        ? all.map((b) => (b.url === added.book.url ? added.book : b))
        : [...all, added.book],
    );
    return added;
  }, []);

  const remove = useCallback(async (url: string) => {
    await api.removeBook(url);
    setBooks((all) => all.filter((b) => b.url !== url));
  }, []);

  const markDone = useCallback((url: string, chapter: string) => {
    setBooks((all) =>
      all.map((b) => (b.url === url ? { ...b, onDisk: { ...b.onDisk, [chapter]: "done" } } : b)),
    );
  }, []);

  const saveReading = useCallback(async (url: string, reading: Reading) => {
    setBooks((all) => all.map((b) => (b.url === url ? { ...b, reading } : b)));
    await api.saveReading(url, reading);
  }, []);

  return { books, settings, reload, add, remove, markDone, saveReading };
}
