import { useEffect, useMemo, useRef } from "react";
import { type Book, type Reading, unitNames } from "../api";
import { useRangeFields } from "../hooks/useRangeFields";
import type { Live } from "../utils/chapterState";
import { groupChapters, resumeIndex } from "../utils/chapters";
import { BookFlap } from "./BookFlap";
import { BookHeader } from "./BookHeader";
import { ChapterGroups } from "./ChapterGroups";
import { ChapterToolbar } from "./ChapterToolbar";
import { SelectionBar } from "./SelectionBar";

interface Props {
  book: Book;
  /** State of the chapters in the current job, when it is about this book. */
  live?: Record<string, Live>;
  selected: ReadonlySet<string>;
  /** A download is running, for this book or another. */
  running: boolean;
  onSelect: (chapters: ReadonlySet<string>) => void;
  onRead: (start: Reading) => void;
  onDownload: (chapters: string[]) => void;
  onRefresh: () => Promise<unknown>;
  onOpenFolder: () => void;
  onRemove: () => void;
}

const noLive: Record<string, Live> = {};

export function BookPanel({ book, live = noLive, selected, running, onSelect, onRead, onDownload, ...actions }: Props) {
  const groups = useMemo(() => groupChapters(book.chapters), [book.chapters]);
  const scroller = useRef<HTMLDivElement>(null);

  const show = (index: number) =>
    scroller.current?.querySelector(`[data-index="${index}"]`)?.scrollIntoView({ block: "center" });
  const firstOf = (chapters: ReadonlySet<string>) => book.chapters.findIndex((chapter) => chapters.has(chapter));

  // Start on the chapter named in the pasted link, else where the downloads stopped
  const start = useRef(selected.size > 0 ? firstOf(selected) : resumeIndex(book));
  useEffect(() => {
    if (start.current > 0) show(start.current);
  }, []);

  // Chapters selected from the toolbar may be out of sight
  const selectAndShow = (chapters: ReadonlySet<string>) => {
    onSelect(chapters);
    show(firstOf(chapters));
  };
  const range = useRangeFields(book.chapters, unitNames[book.unit], selectAndShow);

  return (
    <section className="book">
      <BookHeader book={book} selected={selected} running={running} onRead={onRead} {...actions} />
      <BookFlap book={book} />
      <ChapterToolbar
        book={book}
        selected={selected}
        range={range}
        onPick={(chapters) => {
          range.clear();
          selectAndShow(chapters);
        }}
      />
      <div className="book__chapters" ref={scroller}>
        <ChapterGroups
          book={book}
          groups={groups}
          live={live}
          selected={selected}
          onSelect={(chapters) => {
            range.clear();
            onSelect(chapters);
          }}
        />
      </div>
      <SelectionBar
        book={book}
        selected={selected}
        running={running}
        onDownload={(chapters) => {
          range.clear();
          onDownload(chapters);
        }}
      />
    </section>
  );
}
