import { type CSSProperties, memo } from "react";
import type { OnDisk } from "../api";
import { useChapterPainting } from "../hooks/useChapterPainting";
import { type ChapterState, type Live, chapterState, describeChapter } from "../utils/chapterState";

interface Props {
  chapters: string[];
  onDisk: Record<string, OnDisk>;
  live: Record<string, Live>;
  selected: ReadonlySet<string>;
  onSelect: (selected: ReadonlySet<string>) => void;
}

/** Every chapter of the book as one cell. */
export function ChapterMap({ chapters, onDisk, live, selected, onSelect }: Props) {
  const handlers = useChapterPainting(chapters, selected, onSelect);

  return (
    <div className="chapter-map" role="group" aria-label="Chapitres" {...handlers}>
      {chapters.map((chapter, index) => (
        <Cell
          key={chapter}
          index={index}
          chapter={chapter}
          selected={selected.has(chapter)}
          state={chapterState(onDisk[chapter], live[chapter])}
          progress={live[chapter]?.progress ?? 0}
          description={describeChapter(onDisk[chapter], live[chapter])}
        />
      ))}
    </div>
  );
}

interface CellProps {
  index: number;
  chapter: string;
  selected: boolean;
  state: ChapterState;
  progress: number;
  description: string;
}

// A plain button rather than a Carbon one: a book can have more than a thousand of them.
const Cell = memo(function Cell({ index, chapter, selected, state, progress, description }: CellProps) {
  return (
    <button
      type="button"
      className="chapter-map__cell"
      data-index={index}
      data-state={state}
      tabIndex={index === 0 ? 0 : -1}
      aria-pressed={selected}
      aria-label={`Chapitre ${chapter}, ${description}`}
      title={`Chapitre ${chapter}, ${description}`}
      style={{ "--fill": progress } as CSSProperties}
    >
      {chapter}
    </button>
  );
});
