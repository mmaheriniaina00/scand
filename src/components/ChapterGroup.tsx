import { Checkbox } from "@carbon/react";
import type { OnDisk } from "../api";
import { type Live, chapterState, describeChapter } from "../utils/chapterState";
import type { ChapterGroup as Group } from "../utils/chapters";
import { ChapterCell } from "./ChapterCell";

interface Props {
  group: Group;
  onDisk: Record<string, OnDisk>;
  live: Record<string, Live>;
  selected: ReadonlySet<string>;
  /** Adds the whole group to the selection, or takes it out. */
  onToggle: (add: boolean) => void;
}

export function ChapterGroup({ group, onDisk, live, selected, onToggle }: Props) {
  const { start, chapters } = group;
  const count = chapters.filter((chapter) => selected.has(chapter)).length;
  const all = count === chapters.length;
  const [first, last] = [chapters[0], chapters.at(-1)];
  const name = first === last ? `Chapitre ${first}` : `Chapitres ${first} à ${last}`;

  return (
    <div className="chapter-group" role="group" aria-label={name}>
      <Checkbox
        id={`group-${start}`}
        labelText={name}
        checked={all}
        indeterminate={count > 0 && !all}
        onChange={() => onToggle(!all)}
      />
      <div className="chapter-group__cells">
        {chapters.map((chapter, i) => (
          <ChapterCell
            key={chapter}
            index={start + i}
            chapter={chapter}
            selected={selected.has(chapter)}
            state={chapterState(onDisk[chapter], live[chapter])}
            progress={live[chapter]?.progress ?? 0}
            description={describeChapter(onDisk[chapter], live[chapter])}
          />
        ))}
      </div>
    </div>
  );
}
