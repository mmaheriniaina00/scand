import { useCallback, useState } from "react";

const nothing: ReadonlySet<string> = new Set();

/** Chapters picked in each book, kept while moving from one book to another. */
export function useSelections() {
  const [selections, setSelections] = useState<Record<string, ReadonlySet<string>>>({});

  const select = useCallback(
    (url: string, chapters: ReadonlySet<string>) => setSelections((all) => ({ ...all, [url]: chapters })),
    [],
  );
  const clear = useCallback((url: string) => select(url, nothing), [select]);

  return { selectionOf: (url: string) => selections[url] ?? nothing, select, clear };
}
