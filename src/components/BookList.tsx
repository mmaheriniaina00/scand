import { type Book, siteNames } from "../api";
import { countDone } from "../utils/chapters";

interface Props {
  books: Book[];
  /** URL of the open book. */
  current: string | undefined;
  onOpen: (url: string) => void;
}

export function BookList({ books, current, onOpen }: Props) {
  return (
    <nav className="book-list" aria-label="Bibliothèque">
      <ul>
        {books.map((book) => (
          <li key={book.url}>
            <button
              type="button"
              className="book-list__item"
              aria-current={book.url === current}
              onClick={() => onOpen(book.url)}
            >
              <span className="book-list__title">{book.title}</span>
              <span className="book-list__meta">
                {countDone(book)} sur {book.chapters.length}, {siteNames[book.site]}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}
