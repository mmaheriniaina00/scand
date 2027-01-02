import { Button } from "@carbon/react";
import { ArrowsClockwiseIcon, BookOpenIcon, FolderOpenIcon, type Icon, TrashIcon } from "@phosphor-icons/react";
import { type Book, type Reading, siteNames, unitNames } from "../api";
import { useTask } from "../hooks/useTask";
import { countDone, readingStart } from "../utils/chapters";
import { plural } from "../utils/text";

interface Props {
  book: Book;
  selected: ReadonlySet<string>;
  running: boolean;
  onRead: (start: Reading) => void;
  onRefresh: () => Promise<unknown>;
  onOpenFolder: () => void;
  onRemove: () => void;
}

/** In characters: past this, a title is set smaller to leave room for the chapters. */
const LONG_TITLE = 40;

export function BookHeader({ book, selected, running, onRead, onRefresh, onOpenFolder, onRemove }: Props) {
  const refresh = useTask();
  const unit = unitNames[book.unit];
  const start = readingStart(book, selected);

  const tool = (label: string, icon: Icon, disabled: boolean, onClick: () => void) => (
    <Button
      kind="ghost"
      size="md"
      hasIconOnly
      renderIcon={icon}
      iconDescription={label}
      tooltipPosition="bottom"
      disabled={disabled}
      onClick={onClick}
    />
  );

  return (
    <header className="book-header">
      <h1 className={book.title.length > LONG_TITLE ? "book-header__long" : undefined}>{book.title}</h1>
      <p>
        {plural(book.chapters.length, unit)} sur {siteNames[book.site]}, {countDone(book)} sur ton disque
      </p>
      <div className="book-header__actions">
        {start && (
          <Button size="md" renderIcon={BookOpenIcon} title={`Page ${start.page}`} onClick={() => onRead(start)}>
            {start === book.reading ? "Reprendre" : "Lire"} le {unit} {start.chapter}
          </Button>
        )}
        {tool(
          refresh.busy ? "Actualisation…" : `Actualiser les ${unit}s`,
          ArrowsClockwiseIcon,
          refresh.busy,
          () => void refresh.run(onRefresh),
        )}
        {tool("Ouvrir le dossier", FolderOpenIcon, false, onOpenFolder)}
        {tool("Retirer (fichiers conservés)", TrashIcon, running, onRemove)}
      </div>
    </header>
  );
}
