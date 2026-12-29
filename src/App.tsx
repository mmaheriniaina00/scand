import { useCallback, useEffect, useState } from "react";
import { InlineNotification } from "@carbon/react";
import * as api from "./api";
import { AddBookForm } from "./components/AddBookForm";
import { AppHeader } from "./components/AppHeader";
import { BookList } from "./components/BookList";
import { BookPanel } from "./components/BookPanel";
import { EmptyLibrary } from "./components/EmptyLibrary";
import { JobPanel } from "./components/JobPanel";
import { SettingsModal } from "./components/SettingsModal";
import { useDownload } from "./hooks/useDownload";
import { useLibrary } from "./hooks/useLibrary";
import { useSelections } from "./hooks/useSelections";
import { useTask } from "./hooks/useTask";

export function App() {
  const { run, fail, error, clearError } = useTask();
  const { books, settings, reload, add, remove, markDone } = useLibrary();
  const { selectionOf, select, clear } = useSelections();
  const [currentUrl, setCurrentUrl] = useState<string | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);

  const refresh = useCallback(() => void reload().catch(fail), [reload, fail]);
  const download = useDownload({ onChapterDone: markDone, onFinished: refresh });
  const { job } = download;

  useEffect(refresh, [refresh]);

  const book = books.find((b) => b.url === currentUrl) ?? books[0];

  const addBook = async (url: string) => {
    const { book: added, chapter } = await add(url);
    setCurrentUrl(added.url);
    if (chapter) select(added.url, new Set([chapter]));
  };

  return (
    <div className="app">
      <AppHeader onOpenSettings={settings ? () => setSettingsOpen(true) : undefined} />

      <aside className="library">
        <AddBookForm onAdd={addBook} />
        <BookList books={books} current={book?.url} onOpen={setCurrentUrl} />
      </aside>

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
          settings && <EmptyLibrary />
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
