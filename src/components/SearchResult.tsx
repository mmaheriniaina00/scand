import { Button, Tile } from "@carbon/react";
import { CheckIcon } from "@phosphor-icons/react";
import { type Book, type Hit, siteNames } from "../api";
import { useOpenManga } from "../hooks/useOpenManga";
import type { Result } from "../utils/search";
import { Cover } from "./Cover";
import { VersionPicker } from "./VersionPicker";

interface Props {
  result: Result;
  books: Book[];
  onAdd: (url: string) => Promise<void>;
}

/** A manga and the sites to read it from. */
export function SearchResult({ result, books, onAdd }: Props) {
  const manga = useOpenManga(onAdd);
  // On anime-sama and sushiscan, the URL of a book continues that of its manga
  const isAdded = (hit: Hit) => books.some((book) => book.url.startsWith(hit.url) && book.site === hit.site);

  return (
    <li>
      <Tile className="result">
        <Cover url={result.hits[0]!.url} title={result.title} />
        <div className="result__text">
          <h2>{result.title}</h2>
          {manga.versions.length === 0 && (
            <div className="result__sites" role="group" aria-label={`Ouvrir ${result.title} depuis`}>
              {result.hits.map((hit) => (
                <Button
                  key={hit.url}
                  kind="tertiary"
                  size="sm"
                  renderIcon={isAdded(hit) ? CheckIcon : undefined}
                  title={isAdded(hit) ? "Déjà dans ta bibliothèque" : undefined}
                  disabled={manga.busy}
                  onClick={() => manga.open(hit.url)}
                >
                  {siteNames[hit.site]}
                </Button>
              ))}
            </div>
          )}
          <VersionPicker manga={manga} />
        </div>
      </Tile>
    </li>
  );
}
