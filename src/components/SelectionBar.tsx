import { Button } from "@carbon/react";
import { DownloadSimpleIcon } from "@phosphor-icons/react";
import type { Book } from "../api";
import { formatRange, isDone } from "../utils/chapters";
import { plural } from "../utils/text";

interface Props {
  book: Book;
  selected: ReadonlySet<string>;
  running: boolean;
  onClear: () => void;
  onDownload: (chapters: string[]) => void;
}

export function SelectionBar({ book, selected, running, onClear, onDownload }: Props) {
  const chosen = book.chapters.filter((chapter) => selected.has(chapter));
  const again = chosen.filter((chapter) => isDone(book, chapter)).length;
  const range = formatRange(selected, book.chapters);

  return (
    <footer className="selection-bar">
      {chosen.length > 0 ? (
        <>
          <p className="selection-bar__text">
            <strong>
              {plural(chosen.length, "chapitre")} {chosen.length > 1 ? "choisis" : "choisi"}
              {again > 0 && `, dont ${again} déjà sur ton disque`}
            </strong>
            <span title={range}>{range}</span>
          </p>
          <Button kind="ghost" size="md" onClick={onClear}>
            Effacer
          </Button>
        </>
      ) : (
        <p className="selection-bar__text">
          Clique sur un chapitre, ou glisse pour en prendre plusieurs. Maj + clic prend toute une suite.
        </p>
      )}
      <Button
        size="md"
        renderIcon={DownloadSimpleIcon}
        disabled={running || chosen.length === 0}
        title={running ? "Un téléchargement est déjà en cours" : undefined}
        onClick={() => onDownload(chosen)}
      >
        Télécharger
      </Button>
    </footer>
  );
}
