import { CheckIcon, WarningIcon } from "@phosphor-icons/react";
import { type CSSProperties, memo } from "react";
import type { ChapterState } from "../utils/chapterState";
import { capitalize } from "../utils/text";

interface Props {
  /** Position in the book, read by `useChapterPainting`. */
  index: number;
  /** The word for a chapter in this book. */
  unit: string;
  chapter: string;
  selected: boolean;
  state: ChapterState;
  /** 0 to 1 */
  progress: number;
  description: string;
}

// A plain button rather than a Carbon one: a book can have more than a thousand of them.
export const ChapterCell = memo(function ChapterCell({
  index,
  unit,
  chapter,
  selected,
  state,
  progress,
  description,
}: Props) {
  const label = `${capitalize(unit)} ${chapter}, ${description}`;

  return (
    <button
      type="button"
      className="chapter"
      data-index={index}
      data-state={state}
      tabIndex={index === 0 ? 0 : -1}
      aria-pressed={selected}
      aria-label={label}
      title={label}
      style={{ "--fill": progress } as CSSProperties}
    >
      {chapter}
      {state === "done" && <CheckIcon size={12} weight="bold" />}
      {state === "failed" && <WarningIcon size={12} weight="bold" />}
    </button>
  );
});
