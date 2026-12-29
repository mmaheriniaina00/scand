import { useState } from "react";
import { formatRange, parseRange } from "../utils/chapters";

/**
 * A text field such as "1-20, 35" tied to a selection. While the user types, their text is
 * kept as is; otherwise the field shows the selection.
 */
export function useRangeInput(
  chapters: string[],
  selected: ReadonlySet<string>,
  onSelect: (chapters: ReadonlySet<string>) => void,
) {
  const [draft, setDraft] = useState<string | null>(null);
  const typed = draft === null ? undefined : parseRange(draft, chapters);

  let error = "";
  if (draft?.trim() && typed === null) error = "Écris des numéros ou des plages, par exemple 1-20, 35.";
  else if (typed?.size === 0) error = "Aucun chapitre ne correspond.";

  return {
    value: draft ?? formatRange(selected, chapters),
    error,
    onChange: (text: string) => {
      setDraft(text);
      onSelect(parseRange(text, chapters) ?? new Set());
    },
    onBlur: () => {
      if (!error) setDraft(null);
    },
    /** Selects without typing: the field goes back to showing the selection. */
    pick: (next: ReadonlySet<string>) => {
      setDraft(null);
      onSelect(next);
    },
  };
}
