import { useState } from "react";
import { chaptersBetween } from "../utils/chapters";

const empty = { from: "", to: "" };

/** null when the field is empty, NaN when it is not a number. */
const read = (text: string) => (text.trim() ? Number(text.trim().replace(",", ".")) : null);

/** Two fields, "from" and "to", that select the chapters between them while the user types. */
export function useRangeFields(
  chapters: string[],
  /** The word for a chapter in this book. */
  unit: string,
  onSelect: (chapters: ReadonlySet<string>) => void,
) {
  const [fields, setFields] = useState(empty);

  const find = ({ from, to }: typeof empty) => {
    const ends = [read(from), read(to)] as const;
    if (ends.every((end) => end === null)) return null;
    return ends.some(Number.isNaN) ? undefined : chaptersBetween(...ends, chapters);
  };

  const found = find(fields);
  let error = "";
  if (found === undefined) error = `Écris un numéro de ${unit}, par exemple 12.`;
  else if (found?.size === 0) error = `Aucun ${unit} entre ces numéros.`;

  return {
    ...fields,
    error,
    change: (part: Partial<typeof empty>) => {
      const next = { ...fields, ...part };
      setFields(next);
      onSelect(find(next) ?? new Set());
    },
    /** For when the selection changes by other means: the fields no longer describe it. */
    clear: () => setFields(empty),
  };
}
