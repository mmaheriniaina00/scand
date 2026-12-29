import { useEffect, useRef } from "react";
import type { Book } from "../api";
import { useRangeInput } from "../hooks/useRangeInput";
import type { Live } from "../utils/chapterState";
import { BookHeader } from "./BookHeader";
import { ChapterLegend } from "./ChapterLegend";
import { ChapterMap } from "./ChapterMap";
import { SelectionBar } from "./SelectionBar";

interface Props {
  book: Book;
  /** State of the chapters in the current job, when it is about this book. */
  live?: Record<string, Live>;
  selected: ReadonlySet<string>;
  /** A download is running, for this book or another. */
  running: boolean;
  onSelect: (chapters: ReadonlySet<string>) => void;
  onDownload: (chapters: string[]) => void;
  onRefresh: () => Promise<unknown>;
  onOpenFolder: () => void;
  onRemove: () => void;
}

const noLive: Record<string, Live> = {};

export function BookPanel({ book, live = noLive, selected, running, onSelect, onDownload, ...actions }: Props) {
  const range = useRangeInput(book.chapters, selected, onSelect);
  const scroller = useRef<HTMLDivElement>(null);

  // Start on the chapter named in the pasted link
  useEffect(() => {
    scroller.current?.querySelector("[aria-pressed='true']")?.scrollIntoView({ block: "center" });
  }, []);

  return (
    <section className="book">
      <BookHeader book={book} running={running} {...actions} />
      <ChapterLegend />
      <div className="book__chapters" ref={scroller}>
        <ChapterMap
          chapters={book.chapters}
          onDisk={book.onDisk}
          live={live}
          selected={selected}
          onSelect={range.pick}
        />
      </div>
      <SelectionBar book={book} selected={selected} range={range} running={running} onDownload={onDownload} />
    </section>
  );
}
