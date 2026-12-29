import { useState } from "react";
import * as api from "../api";
import type { Version } from "../api";
import { useTask } from "./useTask";

/**
 * Opens a manga from its URL. When the site has several versions of it, they are returned in
 * `versions` for the user to choose from, and `openVersion` ends the job.
 */
export function useOpenManga(onAdd: (url: string) => Promise<void>) {
  const { busy, error, run, clearError } = useTask();
  const [versions, setVersions] = useState<Version[]>([]);

  const open = (url: string) =>
    run(async () => {
      const found = await api.listVersions(url);
      if (found.length === 1) await onAdd(found[0]!.url);
      else setVersions(found);
    });

  const reset = () => {
    setVersions([]);
    clearError();
  };

  return { busy, error, versions, open, openVersion: (url: string) => run(() => onAdd(url)), reset };
}

export type OpenManga = ReturnType<typeof useOpenManga>;
