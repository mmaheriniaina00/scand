import { useCallback, useEffect, useState } from "react";
import * as api from "../api";
import type { Book, Reading } from "../api";
import { isDone } from "../utils/chapters";

/** Pages left in a chapter when the next one is made ready. */
const AHEAD = 8;

interface Opened {
  chapter: string;
  pages: number;
}

/**
 * Where the user is in a book. Chapters follow each other as long as they are downloaded; after
 * the last page of the others, `ended` is true.
 */
export function useReading(book: Book, start: Reading, onRead: (url: string, reading: Reading) => void) {
  // The page may be past the last one: at the end, or going back into a chapter not opened yet
  const [place, setPlace] = useState(start);
  const [opened, setOpened] = useState<Opened | null>(null);
  const [error, setError] = useState("");
  const { url } = book;
  const { chapter } = place;

  useEffect(() => {
    let stale = false;
    setError("");
    api.openChapter(url, chapter).then(
      (pages) => {
        if (stale) return;
        setOpened({ chapter, pages });
        setPlace((at) => ({ ...at, page: Math.min(Math.max(at.page, 1), pages) }));
      },
      (reason) => !stale && setError(String(reason)),
    );
    return () => {
      stale = true;
    };
  }, [url, chapter]);

  const pages = opened?.chapter === chapter ? opened.pages : null;
  const ended = pages !== null && place.page > pages;
  const page = pages === null ? null : Math.min(place.page, pages);

  const index = book.chapters.indexOf(chapter);
  const next = book.chapters[index + 1];
  const previous = book.chapters[index - 1];
  const nextReady = next !== undefined && isDone(book, next);
  const previousReady = previous !== undefined && isDone(book, previous);

  useEffect(() => {
    if (page !== null) onRead(url, { chapter, page });
  }, [url, chapter, page, onRead]);

  // Glued pages take a few seconds to cut
  const nearEnd = pages !== null && place.page > pages - AHEAD;
  useEffect(() => {
    // An error will show when the user gets there
    if (nearEnd && nextReady) api.openChapter(url, next).catch(() => {});
  }, [url, next, nextReady, nearEnd]);

  const goTo = useCallback((page: number) => setPlace((at) => ({ ...at, page })), []);
  const open = useCallback((chapter: string, page = 1) => setPlace({ chapter, page }), []);

  const forward = () => {
    if (pages === null) return;
    if (place.page < pages) goTo(place.page + 1);
    else if (nextReady) open(next);
    else goTo(pages + 1);
  };

  const back = () => {
    if (pages === null) return;
    if (place.page > 1) goTo(place.page - 1);
    else if (previousReady) open(previous, Number.POSITIVE_INFINITY);
  };

  return { chapter, page, pages, ended, next, error, goTo, open, forward, back };
}
