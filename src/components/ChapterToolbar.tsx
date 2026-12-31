import { InlineNotification, SelectableTag, TextInput } from "@carbon/react";
import { type Book, unitNames } from "../api";
import type { useRangeFields } from "../hooks/useRangeFields";
import { quickPicks } from "../utils/chapters";

interface Props {
  book: Book;
  selected: ReadonlySet<string>;
  range: ReturnType<typeof useRangeFields>;
  onPick: (chapters: ReadonlySet<string>) => void;
}

/** Ways to select many chapters at once. */
export function ChapterToolbar({ book, selected, range, onPick }: Props) {
  const unit = unitNames[book.unit];
  const isPicked = (chapters: string[]) =>
    chapters.length === selected.size && chapters.every((chapter) => selected.has(chapter));

  const field = (end: "from" | "to", label: string, placeholder: string | undefined) => (
    <TextInput
      id={`range-${end}`}
      size="sm"
      hideLabel
      labelText={label}
      placeholder={placeholder}
      inputMode="decimal"
      autoComplete="off"
      value={range[end]}
      onChange={(e) => range.change({ [end]: e.target.value })}
    />
  );

  return (
    <div className="toolbar">
      <div className="toolbar__picks" role="group" aria-label="Choix rapides">
        {quickPicks(book).map(({ label, chapters }) => {
          const picked = isPicked(chapters);
          return (
            <SelectableTag
              key={label}
              size="lg"
              text={`${label} (${chapters.length})`}
              selected={picked}
              onChange={() => onPick(new Set(picked ? [] : chapters))}
            />
          );
        })}
      </div>
      <div className="toolbar__range" role="group" aria-label={`Plage de ${unit}s`}>
        <span aria-hidden="true">Du</span>
        {field("from", `Du ${unit}`, book.chapters[0])}
        <span aria-hidden="true">au</span>
        {field("to", `Au ${unit}`, book.chapters.at(-1))}
      </div>
      {range.error && (
        <InlineNotification
          kind="error"
          lowContrast
          hideCloseButton
          title="Erreur"
          subtitle={range.error}
          statusIconDescription="Erreur"
        />
      )}
    </div>
  );
}
