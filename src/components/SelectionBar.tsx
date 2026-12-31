import { Button } from "@carbon/react";
import { DownloadSimpleIcon } from "@phosphor-icons/react";
import { type Book, unitNames } from "../api";
import { formatRange, isDone } from "../utils/chapters";
import { plural } from "../utils/text";

interface Props {
  book: Book;
  selected: ReadonlySet<string>;
  running: boolean;
  onDownload: (chapters: string[]) => void;
}

export function SelectionBar({ book, selected, running, onDownload }: Props) {
  const chosen = book.chapters.filter((chapter) => selected.has(chapter));
  const again = chosen.filter((chapter) => isDone(book, chapter)).length;
  const range = formatRange(selected, book.chapters);

  return (
    <footer className="selection-bar">
      {chosen.length > 0 ? (
        <p className="selection-bar__text">
          <strong>
            {plural(chosen.length, unitNames[book.unit])} {chosen.length > 1 ? "choisis" : "choisi"}
            {again > 0 && `, dont ${again} déjà sur ton disque`}
          </strong>
          <span title={range}>{range}</span>
        </p>
      ) : (
        <p className="selection-bar__text">
          Clique ou glisse pour choisir, Maj + clic pour toute une suite.
        </p>
      )}
      {!running && chosen.length > 0 && (
        <Button size="sm" renderIcon={DownloadSimpleIcon} onClick={() => onDownload(chosen)}>
          Télécharger
        </Button>
      )}
    </footer>
  );
}
