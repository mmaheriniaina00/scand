import { ClickableTile, Tile } from "@carbon/react";
import { CheckIcon } from "@phosphor-icons/react";
import { useId } from "react";
import type { Book, Hit } from "../api";
import { useOpenManga } from "../hooks/useOpenManga";
import { useSummary } from "../hooks/useSummary";
import { Cover } from "./Cover";
import { VersionPicker } from "./VersionPicker";

interface Props {
  hit: Hit;
  books: Book[];
  onAdd: (url: string) => Promise<void>;
}

/** A manga found by the search. A click anywhere opens it, and adds it if needed. */
export function SearchResult({ hit, books, onAdd }: Props) {
  const manga = useOpenManga(onAdd);
  const { frame, summary } = useSummary<HTMLLIElement>(hit.url);
  const summaryId = useId();
  const choosing = manga.versions.length > 0;
  // On anime-sama and sushiscan, the URL of a book continues that of its manga
  const added = books.some((book) => book.url.startsWith(hit.url) && book.site === hit.site);

  const content = (
    <div className={added ? "result__content result__content--added" : "result__content"}>
      <Cover url={hit.url} title={hit.title} />
      <div className="result__text">
        <h2>{hit.title}</h2>
        {summary && !choosing && (
          <p id={summaryId} className="result__summary">
            {summary}
          </p>
        )}
        <VersionPicker manga={manga} />
      </div>
    </div>
  );

  return (
    <li ref={frame}>
      {choosing ? (
        // The versions are buttons, which cannot be inside another one
        <Tile className="result">{content}</Tile>
      ) : (
        <ClickableTile
          className="result"
          role="button"
          aria-label={`${added ? "Ouvrir" : "Ajouter"} ${hit.title}`}
          aria-describedby={summary ? summaryId : undefined}
          title={added ? "Déjà dans ta bibliothèque" : undefined}
          renderIcon={added ? CheckIcon : undefined}
          disabled={manga.busy}
          onClick={() => void manga.open(hit.url)}
        >
          {content}
        </ClickableTile>
      )}
    </li>
  );
}
