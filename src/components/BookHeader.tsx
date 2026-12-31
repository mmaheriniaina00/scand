import { Button } from "@carbon/react";
import { ArrowsClockwiseIcon, BookOpenIcon, FolderOpenIcon, TrashIcon } from "@phosphor-icons/react";
import { type Book, type Reading, siteNames, unitNames } from "../api";
import { useTask } from "../hooks/useTask";
import { countDone, readingStart } from "../utils/chapters";
import { capitalize, plural } from "../utils/text";
import { Cover } from "./Cover";

interface Props {
  book: Book;
  selected: ReadonlySet<string>;
  running: boolean;
  onRead: (start: Reading) => void;
  onRefresh: () => Promise<unknown>;
  onOpenFolder: () => void;
  onRemove: () => void;
}

export function BookHeader({ book, selected, running, onRead, onRefresh, onOpenFolder, onRemove }: Props) {
  const refresh = useTask();
  const unit = unitNames[book.unit];
  const start = readingStart(book, selected);

  return (
    <header className="book-header">
      <Cover url={book.url} title={book.title} />
      <div className="book-header__text">
        <h1>{book.title}</h1>
        <p>
          {plural(book.chapters.length, unit)} sur {siteNames[book.site]}, {countDone(book)} sur ton disque
        </p>
        <div className="book-header__actions">
          <Button
            kind="ghost"
            size="sm"
            renderIcon={BookOpenIcon}
            disabled={!start}
            title={start ? `${capitalize(unit)} ${start.chapter}, page ${start.page}` : `Télécharge d'abord un ${unit}`}
            onClick={() => start && onRead(start)}
          >
            {start && start === book.reading ? "Reprendre" : "Lire"}
          </Button>
          <Button
            kind="ghost"
            size="sm"
            renderIcon={ArrowsClockwiseIcon}
            disabled={refresh.busy}
            onClick={() => refresh.run(onRefresh)}
          >
            {refresh.busy ? "Actualisation…" : `Actualiser les ${unit}s`}
          </Button>
          <Button kind="ghost" size="sm" renderIcon={FolderOpenIcon} onClick={onOpenFolder}>
            Ouvrir le dossier
          </Button>
          <Button
            kind="ghost"
            size="sm"
            renderIcon={TrashIcon}
            disabled={running}
            title="Les fichiers téléchargés sont conservés"
            onClick={onRemove}
          >
            Retirer de la liste
          </Button>
        </div>
      </div>
    </header>
  );
}
