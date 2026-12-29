import { Button, TextInput } from "@carbon/react";
import { DownloadSimpleIcon } from "@phosphor-icons/react";
import type { Book } from "../api";
import type { useRangeInput } from "../hooks/useRangeInput";
import { isDone } from "../utils/chapters";
import { plural } from "../utils/text";

interface Props {
  book: Book;
  selected: ReadonlySet<string>;
  range: ReturnType<typeof useRangeInput>;
  running: boolean;
  onDownload: (chapters: string[]) => void;
}

export function SelectionBar({ book, selected, range, running, onDownload }: Props) {
  const chosen = book.chapters.filter((chapter) => selected.has(chapter));
  const missing = book.chapters.filter((chapter) => !isDone(book, chapter));

  return (
    <footer className="selection-bar">
      <TextInput
        id="range"
        labelText="Chapitres choisis"
        placeholder="1-20, 35"
        spellCheck={false}
        value={range.value}
        invalid={Boolean(range.error)}
        invalidText={range.error}
        onChange={(e) => range.onChange(e.target.value)}
        onBlur={range.onBlur}
      />
      <Button
        kind="tertiary"
        size="md"
        disabled={missing.length === 0}
        onClick={() => range.pick(new Set(missing))}
      >
        Choisir les manquants
      </Button>
      <Button
        size="md"
        renderIcon={DownloadSimpleIcon}
        disabled={running || chosen.length === 0}
        onClick={() => {
          range.pick(selected);
          onDownload(chosen);
        }}
      >
        {chosen.length > 0 ? `Télécharger ${plural(chosen.length, "chapitre")}` : "Télécharger"}
      </Button>
    </footer>
  );
}
