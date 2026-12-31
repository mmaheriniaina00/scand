import { Button, Select, SelectItem } from "@carbon/react";
import { ArrowLeftIcon, ArrowRightIcon, CornersInIcon, CornersOutIcon, XIcon } from "@phosphor-icons/react";
import { type Book, unitNames } from "../api";
import { isDone } from "../utils/chapters";
import { capitalize } from "../utils/text";

interface Props {
  book: Book;
  chapter: string;
  /** null until the chapter is open. */
  page: number | null;
  pages: number | null;
  rightToLeft: boolean;
  fullscreen: boolean;
  onChapter: (chapter: string) => void;
  onPage: (page: number) => void;
  onToggleDirection: () => void;
  onToggleFullscreen: () => void;
  onClose: () => void;
}

export function ReadingBar({ book, chapter, page, pages, rightToLeft, fullscreen, ...on }: Props) {
  const unit = capitalize(unitNames[book.unit]);
  const readable = book.chapters.filter((c) => c === chapter || isDone(book, c));

  return (
    <header className="reading-bar">
      <Button
        kind="ghost"
        size="md"
        hasIconOnly
        renderIcon={XIcon}
        iconDescription="Fermer (Échap)"
        tooltipPosition="bottom"
        tooltipAlignment="start"
        onClick={on.onClose}
      />
      <h1 title={book.title}>{book.title}</h1>
      <Select
        id="reading-chapter"
        size="md"
        hideLabel
        labelText={unit}
        value={chapter}
        onChange={(e) => on.onChapter(e.target.value)}
      >
        {readable.map((c) => (
          <SelectItem key={c} value={c} text={`${unit} ${c}`} />
        ))}
      </Select>
      <Select
        id="reading-page"
        size="md"
        hideLabel
        labelText="Page"
        disabled={pages === null}
        value={page ?? 1}
        onChange={(e) => on.onPage(Number(e.target.value))}
      >
        {Array.from({ length: pages ?? 1 }, (_, i) => (
          <SelectItem key={i} value={i + 1} text={`Page ${i + 1}`} />
        ))}
      </Select>
      <Button
        kind="ghost"
        size="md"
        renderIcon={rightToLeft ? ArrowLeftIcon : ArrowRightIcon}
        title="Changer le sens de lecture"
        onClick={on.onToggleDirection}
      >
        {rightToLeft ? "De droite à gauche" : "De gauche à droite"}
      </Button>
      <Button
        kind="ghost"
        size="md"
        hasIconOnly
        renderIcon={fullscreen ? CornersInIcon : CornersOutIcon}
        iconDescription={fullscreen ? "Quitter le plein écran (F11)" : "Plein écran (F11)"}
        tooltipPosition="bottom"
        tooltipAlignment="end"
        onClick={on.onToggleFullscreen}
      />
    </header>
  );
}
