import { Button, InlineLoading, InlineNotification, Search as SearchField } from "@carbon/react";
import { type Book, siteNames, sites } from "../api";
import { useOpenManga } from "../hooks/useOpenManga";
import type { Search } from "../hooks/useSearch";
import { SearchResult } from "./SearchResult";
import { VersionPicker } from "./VersionPicker";

interface Props {
  search: Search;
  books: Book[];
  /** Adds the book of this URL if needed, then shows it. */
  onAdd: (url: string) => Promise<void>;
}

const listOfSites = new Intl.ListFormat("fr").format(sites.map((site) => siteNames[site]));

/** Where a manga is found, by its title or by a link to it. */
export function SearchPage({ search, books, onAdd }: Props) {
  const { text, link, results, errors, pending, finished } = search;
  const pasted = useOpenManga(onAdd);

  return (
    <section className="search">
      <form
        className="search__form"
        onSubmit={(e) => {
          e.preventDefault();
          if (link) void pasted.open(text);
        }}
      >
        <h1>Quel manga cherches-tu ?</h1>
        <SearchField
          id="search"
          size="lg"
          autoFocus
          labelText="Titre ou lien du manga"
          placeholder="Un titre, ou le lien de sa page"
          closeButtonLabelText="Effacer"
          spellCheck={false}
          value={text}
          onChange={(e) => {
            search.setText(e.target.value);
            pasted.reset();
          }}
        />
        {link && pasted.versions.length === 0 && (
          <Button type="submit" size="md" disabled={pasted.busy}>
            {pasted.busy ? "Ouverture…" : "Ouvrir ce lien"}
          </Button>
        )}
        <VersionPicker manga={pasted} />
      </form>

      <div className="search__results">
        {!text.trim() && <p className="search__note">scand cherche sur {listOfSites}.</p>}
        <ul>
          {results.map((result) => (
            <SearchResult key={result.title} result={result} books={books} onAdd={onAdd} />
          ))}
        </ul>
        {pending && <InlineLoading description="Recherche sur les sites…" iconDescription="Chargement" />}
        {finished && results.length === 0 && errors.length === 0 && (
          <p className="search__note">
            Aucun manga trouvé. Essaie avec moins de mots, ou avec le titre original.
          </p>
        )}
        {errors.map((error) => (
          <InlineNotification
            key={error}
            kind="error"
            lowContrast
            hideCloseButton
            title="Un site manque"
            subtitle={error}
            statusIconDescription="Erreur"
          />
        ))}
      </div>
    </section>
  );
}
