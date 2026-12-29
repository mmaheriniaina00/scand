import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../api";
import type { Book } from "../api";
import { type Job, advance, isRunning, newJob } from "../utils/job";

interface Handlers {
  onChapterDone: (url: string, chapter: string) => void;
  onFinished: () => void;
}

/** The only download job there can be, kept up to date by the events of the Rust side. */
export function useDownload(handlers: Handlers) {
  const [job, setJob] = useState<Job | null>(null);
  const jobUrl = useRef<string | null>(null);
  const latest = useRef(handlers);

  useEffect(() => {
    latest.current = handlers;
  });

  useEffect(() => {
    const unlisten = api.onDownload((event) => {
      setJob((j) => j && advance(j, event));
      if (event.type === "chapter-done" && jobUrl.current) {
        latest.current.onChapterDone(jobUrl.current, event.chapter);
      }
      if (event.type === "finished") latest.current.onFinished();
    });
    return () => void unlisten.then((stop) => stop());
  }, []);

  /** Rejects with a message to show when the job cannot start. */
  const start = useCallback(async (book: Book, chapters: string[]) => {
    jobUrl.current = book.url;
    setJob(newJob(book, chapters));
    try {
      await api.startDownload(book.url, chapters);
    } catch (reason) {
      setJob(null);
      throw reason;
    }
  }, []);

  const dismiss = useCallback(() => setJob(null), []);

  return { job, running: isRunning(job), start, cancel: api.cancelDownload, dismiss };
}
