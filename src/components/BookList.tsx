import { ContainedList, ContainedListItem } from "@carbon/react";
import type { Book } from "../api";
import { countDone } from "../utils/chapters";
import { Cover } from "./Cover";

interface Props {
  books: Book[];
  /** URL of the open book. */
  current: string | undefined;
  onOpen: (url: string) => void;
}

export function BookList({ books, current, onOpen }: Props) {
  return (
    <ContainedList className="book-list" label="Bibliothèque" kind="on-page" size="lg">
      {books.map((book) => (
        <ContainedListItem key={book.url} aria-current={book.url === current} onClick={() => onOpen(book.url)}>
          <span className="book-list__item">
            <Cover url={book.url} title={book.title} />
            <span>
              <span className="book-list__title">{book.title}</span>
              <span className="book-list__meta">
                {countDone(book)} sur {book.chapters.length}
              </span>
            </span>
          </span>
        </ContainedListItem>
      ))}
    </ContainedList>
  );
}
