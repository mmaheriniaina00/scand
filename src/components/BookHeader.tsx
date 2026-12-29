import { Button } from "@carbon/react";
import { ArrowsClockwiseIcon, FolderOpenIcon, TrashIcon } from "@phosphor-icons/react";
import { type Book, siteNames } from "../api";
import { useTask } from "../hooks/useTask";
import { countDone } from "../utils/chapters";
import { plural } from "../utils/text";
import { Cover } from "./Cover";

interface Props {
  book: Book;
  running: boolean;
  onRefresh: () => Promise<unknown>;
  onOpenFolder: () => void;
  onRemove: () => void;
}

export function BookHeader({ book, running, onRefresh, onOpenFolder, onRemove }: Props) {
  const refresh = useTask();

  return (
    <header className="book-header">
      <Cover url={book.url} title={book.title} />
      <div className="book-header__text">
        <h1>{book.title}</h1>
        <p>
          {plural(book.chapters.length, "chapitre")} sur {siteNames[book.site]}, {countDone(book)} sur ton disque
        </p>
        <div className="book-header__actions">
          <Button
            kind="ghost"
            size="sm"
            renderIcon={ArrowsClockwiseIcon}
            disabled={refresh.busy}
            onClick={() => refresh.run(onRefresh)}
          >
            {refresh.busy ? "Actualisation…" : "Actualiser les chapitres"}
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
