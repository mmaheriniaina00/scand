import { type FormEvent, useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import type { Book, DownloadEvent, Settings } from "./api";
import { ChapterMap, type Live } from "./ChapterMap";
import { formatRange, parseRange, plural } from "./chapters";
import { SettingsDialog } from "./SettingsDialog";

interface Job {
  url: string;
  title: string;
  chapters: string[];
  live: Record<string, Live>;
  /** The CBZ of the whole book is being written. */
  bundling: boolean;
  finished: "no" | "done" | "cancelled";
  error: string | null;
}

const nothing: Set<string> = new Set();
const noLive: Record<string, Live> = {};

function advance(job: Job, event: DownloadEvent): Job {
  if (event.type === "finished") {
    const failed = Object.entries(job.live).filter(([, live]) => live.state === "failed");
    return {
      ...job,
      live: Object.fromEntries(failed),
      bundling: false,
      finished: event.cancelled ? "cancelled" : "done",
      error: event.error,
    };
  }
  if (event.type === "bundling") return { ...job, bundling: true };
  const live = { ...job.live };
  switch (event.type) {
    case "chapter-started":
      live[event.chapter] = { state: "active", progress: 0 };
      break;
    case "pages":
      live[event.chapter] = { state: "active", progress: event.done / event.total };
      break;
    case "chapter-done":
      delete live[event.chapter];
      break;
    case "chapter-failed":
      live[event.chapter] = { state: "failed", progress: 0, message: event.message };
  }
  return { ...job, live };
}

export function App() {
  const [books, setBooks] = useState<Book[]>([]);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [currentUrl, setCurrentUrl] = useState<string | null>(null);
  const [selections, setSelections] = useState<Record<string, Set<string>>>({});
  const [job, setJob] = useState<Job | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [error, setError] = useState("");
  const jobUrl = useRef<string | null>(null);

  const book = books.find((b) => b.url === currentUrl) ?? books[0];
  const running = job?.finished === "no";

  const reload = useCallback(async () => {
    try {
      const library = await api.loadLibrary();
      setBooks(library.books);
      setSettings(library.settings);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void reload();
    const unlisten = api.onDownload((event) => {
      setJob((j) => j && advance(j, event));
      if (event.type === "chapter-done") {
        setBooks((all) =>
          all.map((b) =>
            b.url === jobUrl.current ? { ...b, onDisk: { ...b.onDisk, [event.chapter]: "done" } } : b,
          ),
        );
      }
      if (event.type === "finished") void reload();
    });
    return () => void unlisten.then((stop) => stop());
  }, [reload]);

  const select = (url: string, chapters: Set<string>) => setSelections((s) => ({ ...s, [url]: chapters }));

  const add = async (url: string) => {
    const { book: added, chapter } = await api.addBook(url);
    setBooks((all) =>
      all.some((b) => b.url === added.url) ? all.map((b) => (b.url === added.url ? added : b)) : [...all, added],
    );
    setCurrentUrl(added.url);
    if (chapter) select(added.url, new Set([chapter]));
  };

  const attempt = async (action: () => Promise<unknown>) => {
    setError("");
    try {
      await action();
    } catch (e) {
      setError(String(e));
    }
  };

  const download = (target: Book, chapters: string[]) =>
    attempt(async () => {
      const live = Object.fromEntries(chapters.map((c) => [c, { state: "queued", progress: 0 } as Live]));
      jobUrl.current = target.url;
      setJob({ url: target.url, title: target.title, chapters, live, bundling: false, finished: "no", error: null });
      try {
        await api.startDownload(target.url, chapters);
        select(target.url, nothing);
      } catch (e) {
        setJob(null);
        throw e;
      }
    });

  const remove = (target: Book) =>
    attempt(async () => {
      await api.removeBook(target.url);
      setBooks((all) => all.filter((b) => b.url !== target.url));
    });

  return (
    <div className="app">
      <aside>
        <AddBook onAdd={add} />
        <nav aria-label="Bibliothèque">
          {books.map((b) => {
            const done = Object.values(b.onDisk).filter((s) => s === "done").length;
            return (
              <button
                type="button"
                key={b.url}
                className="book"
                aria-current={b.url === book?.url}
                onClick={() => setCurrentUrl(b.url)}
              >
                <span className="book-title">{b.title}</span>
                <span className="book-meta">
                  {done} sur {b.chapters.length}, {api.siteNames[b.site]}
                </span>
              </button>
            );
          })}
        </nav>
        <button type="button" className="quiet" onClick={() => setSettingsOpen(true)} disabled={!settings}>
          Réglages
        </button>
      </aside>

      <main>
        {error && (
          <p className="error banner" role="alert">
            {error}
            <button type="button" className="quiet" onClick={() => setError("")}>
              Fermer
            </button>
          </p>
        )}
        {book ? (
          <BookPanel
            key={book.url}
            book={book}
            live={job?.url === book.url ? job.live : noLive}
            selected={selections[book.url] ?? nothing}
            running={running}
            onSelect={(chapters) => select(book.url, chapters)}
            onDownload={(chapters) => download(book, chapters)}
            onRefresh={() => attempt(() => add(book.url))}
            onOpenFolder={() => attempt(() => api.openBookFolder(book.url))}
            onRemove={() => remove(book)}
          />
        ) : (
          settings && <Empty />
        )}
        {job && <JobBar job={job} onCancel={() => attempt(api.cancelDownload)} onDismiss={() => setJob(null)} />}
      </main>

      {settingsOpen && settings && (
        <SettingsDialog
          settings={settings}
          onClose={() => setSettingsOpen(false)}
          onSaved={() => {
            setSettingsOpen(false);
            void reload();
          }}
        />
      )}
    </div>
  );
}

function AddBook({ onAdd }: { onAdd: (url: string) => Promise<void> }) {
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await onAdd(url);
      setUrl("");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="add" onSubmit={submit}>
      <label htmlFor="url">Lien du manga</label>
      <input
        id="url"
        value={url}
        onChange={(e) => {
          setUrl(e.target.value);
          setError("");
        }}
        placeholder="https://"
        spellCheck={false}
        aria-invalid={Boolean(error)}
        aria-describedby={error ? "url-error" : undefined}
      />
      {error && (
        <p className="error" id="url-error" role="alert">
          {error}
        </p>
      )}
      <button type="submit" className="primary" disabled={busy || !url.trim()}>
        {busy ? "Lecture du site…" : "Ajouter"}
      </button>
    </form>
  );
}

interface BookPanelProps {
  book: Book;
  live: Record<string, Live>;
  selected: Set<string>;
  running: boolean;
  onSelect: (chapters: Set<string>) => void;
  onDownload: (chapters: string[]) => void;
  onRefresh: () => Promise<void>;
  onOpenFolder: () => void;
  onRemove: () => void;
}

function BookPanel(props: BookPanelProps) {
  const { book, live, selected, running, onSelect, onDownload } = props;
  const [draft, setDraft] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const chosen = book.chapters.filter((c) => selected.has(c));
  const missing = book.chapters.filter((c) => book.onDisk[c] !== "done");
  const typed = draft === null ? undefined : parseRange(draft, book.chapters);
  const rangeError =
    draft?.trim() && typed === null
      ? "Écris des numéros ou des plages, par exemple 1-20, 35."
      : typed?.size === 0
        ? "Aucun chapitre ne correspond."
        : "";

  const scroller = useRef<HTMLDivElement>(null);

  // Start on the chapter named in the pasted link
  useEffect(() => {
    scroller.current?.querySelector("[aria-pressed='true']")?.scrollIntoView({ block: "center" });
  }, []);

  const refresh = async () => {
    setRefreshing(true);
    await props.onRefresh();
    setRefreshing(false);
  };

  return (
    <section className="panel">
      <header>
        <h1>{book.title}</h1>
        <div className="buttons">
          <button type="button" className="quiet" onClick={refresh} disabled={refreshing}>
            {refreshing ? "Recherche…" : "Chercher les nouveaux chapitres"}
          </button>
          <button type="button" className="quiet" onClick={props.onOpenFolder}>
            Ouvrir le dossier
          </button>
          <button
            type="button"
            className="quiet"
            onClick={props.onRemove}
            disabled={running}
            title="Les fichiers téléchargés sont conservés"
          >
            Retirer de la liste
          </button>
        </div>
      </header>

      <div className="scroll" ref={scroller}>
        <ChapterMap
          chapters={book.chapters}
          onDisk={book.onDisk}
          live={live}
          selected={selected}
          onSelect={(next) => {
            setDraft(null);
            onSelect(next);
          }}
        />
      </div>

      <footer>
        <div className="range">
          <label htmlFor="range">Chapitres choisis</label>
          <input
            id="range"
            value={draft ?? formatRange(selected, book.chapters)}
            placeholder="1-20, 35"
            spellCheck={false}
            aria-invalid={Boolean(rangeError)}
            onChange={(e) => {
              setDraft(e.target.value);
              onSelect(parseRange(e.target.value, book.chapters) ?? nothing);
            }}
            onBlur={() => !rangeError && setDraft(null)}
          />
          {rangeError && (
            <span className="error" role="alert">
              {rangeError}
            </span>
          )}
        </div>
        <button
          type="button"
          className="quiet"
          disabled={missing.length === 0}
          onClick={() => {
            setDraft(null);
            onSelect(new Set(missing));
          }}
        >
          Choisir les manquants
        </button>
        <button
          type="button"
          className="primary"
          disabled={running || chosen.length === 0}
          onClick={() => {
            setDraft(null);
            onDownload(chosen);
          }}
        >
          {chosen.length > 0 ? `Télécharger ${plural(chosen.length, "chapitre")}` : "Télécharger"}
        </button>
      </footer>
    </section>
  );
}

function JobBar({ job, onCancel, onDismiss }: { job: Job; onCancel: () => void; onDismiss: () => void }) {
  const entries = Object.entries(job.live);
  const failed = entries.filter(([, l]) => l.state === "failed");
  const active = entries.find(([, l]) => l.state === "active");
  const waiting = entries.filter(([, l]) => l.state === "queued").length;
  const settled = job.chapters.length - waiting - (active ? 1 : 0);
  const progress = job.bundling ? 1 : (settled + (active?.[1].progress ?? 0)) / job.chapters.length;
  const saved = job.chapters.length - failed.length;

  let status: string;
  if (job.finished === "cancelled") {
    status = "Téléchargement arrêté. Les images déjà reçues seront réutilisées.";
  } else if (job.finished === "done") {
    status = `${plural(saved, "chapitre")} sur ${job.chapters.length} enregistré${saved > 1 ? "s" : ""}.`;
  } else if (job.bundling) {
    status = "Regroupement des chapitres dans un seul CBZ…";
  } else {
    status = active ? `Chapitre ${active[0]}, ${settled + 1} sur ${job.chapters.length}` : "Préparation…";
  }

  return (
    <div className="job">
      <div className="job-line">
        <strong>{job.title}</strong>
        <span role="status">{status}</span>
        {job.finished === "no" ? (
          <button type="button" className="quiet" onClick={onCancel} disabled={job.bundling}>
            Arrêter
          </button>
        ) : (
          <button type="button" className="quiet" onClick={onDismiss}>
            Fermer
          </button>
        )}
      </div>
      {job.finished === "no" && <progress value={progress} aria-label="Progression du téléchargement" />}
      {job.error && <p role="alert">{job.error}</p>}
      {failed.length > 0 && (
        <details>
          <summary>{plural(failed.length, "chapitre")} en échec</summary>
          <ul>
            {failed.map(([chapter, l]) => (
              <li key={chapter}>
                Chapitre {chapter} : {l.message}
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

function Empty() {
  return (
    <section className="empty">
      <h1>Colle le lien d'un manga</h1>
      <p>scand affiche tous ses chapitres. Tu choisis, il télécharge et crée les fichiers CBZ.</p>
      <ul>
        <li>https://anime-sama.tv/catalogue/berserk/scan/vf/</li>
        <li>https://www.scan-vf.net/one_piece</li>
        <li>https://lelscan.net/one-piece/</li>
      </ul>
    </section>
  );
}
