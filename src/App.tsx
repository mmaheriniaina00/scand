import { useCallback, useEffect, useState } from "react";
import { InlineNotification } from "@carbon/react";
import * as api from "./api";
import { BookPanel } from "./components/BookPanel";
import { JobPanel } from "./components/JobPanel";
import { SearchPage } from "./components/SearchPage";
import { SettingsModal } from "./components/SettingsModal";
import { Sidebar } from "./components/Sidebar";
import { useDownload } from "./hooks/useDownload";
import { useLibrary } from "./hooks/useLibrary";
import { useSearch } from "./hooks/useSearch";
import { useSelections } from "./hooks/useSelections";
import { useSplash } from "./hooks/useSplash";
import { useTask } from "./hooks/useTask";

/** Page shown instead of a book. */
const SEARCH = "search";

export function App() {
  const { run, fail, error, clearError } = useTask();
  const { books, settings, reload, add, remove, markDone } = useLibrary();
  const { selectionOf, select, clear } = useSelections();
  const search = useSearch();
  /** `SEARCH` or the URL of a book. Without one, the first book is shown. */
  const [page, setPage] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const refresh = useCallback(() => void reload().catch(fail), [reload, fail]);
  const download = useDownload({ onChapterDone: markDone, onFinished: refresh });
  const { job } = download;

  useEffect(refresh, [refresh]);
  useSplash(!settings && !error);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.key.toLowerCase() !== "k") return;
      e.preventDefault();
      setPage(SEARCH);
      document.getElementById("search")?.focus();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const book = page === SEARCH ? undefined : (books.find((b) => b.url === page) ?? books[0]);

  const addBook = async (url: string) => {
    const { book: added, chapter } = await add(url);
    setPage(added.url);
    if (chapter) select(added.url, new Set([chapter]));
  };

  return (
    <div className="app">
      <Sidebar
        books={books}
        current={book?.url}
        onSearch={() => setPage(SEARCH)}
        onOpen={setPage}
        onOpenSettings={settings ? () => setSettingsOpen(true) : undefined}
      />

      <main className="content">
        {error && (
          <InlineNotification
            className="content__error"
            kind="error"
            lowContrast
            title="Erreur"
            subtitle={error}
            aria-label="Fermer"
            statusIconDescription="Erreur"
            onClose={() => {
              clearError();
              return false;
            }}
          />
        )}
        {book ? (
          <BookPanel
            key={book.url}
            book={book}
            live={job?.url === book.url ? job.live : undefined}
            selected={selectionOf(book.url)}
            running={download.running}
            onSelect={(chapters) => select(book.url, chapters)}
            onDownload={(chapters) =>
              run(async () => {
                await download.start(book, chapters);
                clear(book.url);
              })
            }
            onRefresh={() => run(() => addBook(book.url))}
            onOpenFolder={() => run(() => api.openBookFolder(book.url))}
            onRemove={() => run(() => remove(book.url))}
          />
        ) : (
          settings && <SearchPage search={search} books={books} onAdd={addBook} />
        )}
        {job && <JobPanel job={job} onCancel={() => run(download.cancel)} onDismiss={download.dismiss} />}
      </main>

      {settingsOpen && settings && (
        <SettingsModal
          settings={settings}
          onClose={() => setSettingsOpen(false)}
          onSaved={() => {
            setSettingsOpen(false);
            refresh();
          }}
        />
      )}
    </div>
  );
}
