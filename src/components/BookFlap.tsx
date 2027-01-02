import type { Book } from "../api";
import { useSummary } from "../hooks/useSummary";
import { Cover } from "./Cover";

/** What the book is about, next to its chapters: like the flap of a jacket, its image then its summary. */
export function BookFlap({ book }: { book: Book }) {
  const { frame, summary } = useSummary<HTMLElement>(book.url);

  return (
    <aside ref={frame} className="book-flap" aria-label="Résumé">
      <Cover url={book.url} title={book.title} whole />
      {/* It scrolls when it is long, so the keyboard must reach it */}
      {summary && (
        <div className="book-flap__summary" tabIndex={0}>
          {summary.split("\n").map((paragraph, i) => (
            <p key={i}>{paragraph}</p>
          ))}
        </div>
      )}
    </aside>
  );
}
