import { type Book, unitNames } from "../api";
import { useChapterPainting } from "../hooks/useChapterPainting";
import type { Live } from "../utils/chapterState";
import type { ChapterGroup as Group } from "../utils/chapters";
import { ChapterGroup } from "./ChapterGroup";

interface Props {
  book: Book;
  groups: Group[];
  live: Record<string, Live>;
  selected: ReadonlySet<string>;
  onSelect: (selected: ReadonlySet<string>) => void;
}

/** Every chapter of the book, in groups that can be selected as a whole. */
export function ChapterGroups({ book, groups, live, selected, onSelect }: Props) {
  const handlers = useChapterPainting(book.chapters, selected, onSelect);

  const toggle = (chapters: string[], add: boolean) => {
    const next = new Set(selected);
    for (const chapter of chapters) {
      if (add) next.add(chapter);
      else next.delete(chapter);
    }
    onSelect(next);
  };

  return (
    <div className="chapters" {...handlers}>
      {groups.map((group) => (
        <ChapterGroup
          key={group.start}
          unit={unitNames[book.unit]}
          group={group}
          onDisk={book.onDisk}
          live={live}
          selected={selected}
          onToggle={(add) => toggle(group.chapters, add)}
        />
      ))}
    </div>
  );
}
