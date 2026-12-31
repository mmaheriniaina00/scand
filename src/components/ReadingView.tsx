import { useEffect, useRef, useState } from "react";
import { InlineLoading } from "@carbon/react";
import { type Book, type Reading, unitNames } from "../api";
import { useFullscreen } from "../hooks/useFullscreen";
import { usePixelSize } from "../hooks/usePixelSize";
import { useReading } from "../hooks/useReading";
import { useReadingDirection } from "../hooks/useReadingDirection";
import { useReadingKeys } from "../hooks/useReadingKeys";
import { capitalize } from "../utils/text";
import { ReadingBar } from "./ReadingBar";
import { ReadingEnd } from "./ReadingEnd";
import { ReadingPages } from "./ReadingPages";

interface Props {
  book: Book;
  start: Reading;
  /** A download is running, for this book or another. */
  downloading: boolean;
  onRead: (url: string, reading: Reading) => void;
  onDownload: (chapter: string) => void;
  onClose: () => void;
}

/** Reads a book one page at a time, like an e-reader: the sides turn the page, the middle opens the bar. */
export function ReadingView({ book, start, downloading, onRead, onDownload, onClose }: Props) {
  const reading = useReading(book, start, onRead);
  const { chapter, page, pages, ended, error } = reading;
  const { rightToLeft, toggle: toggleDirection } = useReadingDirection();
  const { fullscreen, toggle: toggleFullscreen } = useFullscreen();
  const [barOpen, setBarOpen] = useState(true);
  const stage = useRef<HTMLDivElement>(null);
  const size = usePixelSize(stage);

  // Takes the focus from the button that opened the view, now gone
  useEffect(() => stage.current?.focus(), []);

  const turn = (go: () => void) => () => {
    setBarOpen(false);
    go();
  };
  const forward = turn(reading.forward);
  const back = turn(reading.back);
  const [left, right] = rightToLeft ? [forward, back] : [back, forward];
  const toggleBar = () => setBarOpen((open) => !open);

  useReadingKeys({
    left,
    right,
    forward,
    back,
    first: turn(() => reading.goTo(1)),
    last: turn(() => pages !== null && reading.goTo(pages)),
    menu: toggleBar,
    fullscreen: toggleFullscreen,
    close: onClose,
  });

  const zone = (side: "left" | "middle" | "right", label: string, onClick: () => void) => (
    <button
      type="button"
      className={`reading__zone reading__zone--${side}`}
      tabIndex={-1}
      aria-label={label}
      // Without the focus, which would give the space bar to the last side clicked
      onMouseDown={(e) => e.preventDefault()}
      onClick={onClick}
    />
  );

  return (
    <main className="reading" aria-label={`Lecture de ${book.title}`}>
      {barOpen && (
        <ReadingBar
          book={book}
          chapter={chapter}
          page={page}
          pages={pages}
          rightToLeft={rightToLeft}
          fullscreen={fullscreen}
          onChapter={reading.open}
          onPage={reading.goTo}
          onToggleDirection={toggleDirection}
          onToggleFullscreen={toggleFullscreen}
          onClose={onClose}
        />
      )}

      <div className="reading__stage" ref={stage} tabIndex={-1}>
        {page !== null && size && (
          <ReadingPages url={book.url} chapter={chapter} page={page} pages={pages!} size={size} hidden={ended} />
        )}
        {pages === null && !error && <InlineLoading className="reading__loading" description="Préparation des pages…" />}
        {zone("left", rightToLeft ? "Page suivante" : "Page précédente", left)}
        {zone("middle", "Afficher ou cacher la barre", toggleBar)}
        {zone("right", rightToLeft ? "Page précédente" : "Page suivante", right)}
        {(ended || error) && (
          <ReadingEnd
            unit={unitNames[book.unit]}
            chapter={chapter}
            next={reading.next}
            error={error}
            downloading={downloading}
            onDownload={onDownload}
            onClose={onClose}
          />
        )}
      </div>

      <footer className="reading__status">
        <span>
          {capitalize(unitNames[book.unit])} {chapter}
        </span>
        <span role="status">{page !== null && `${page} / ${pages}`}</span>
      </footer>
    </main>
  );
}
