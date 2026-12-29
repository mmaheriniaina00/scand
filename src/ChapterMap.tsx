import { type CSSProperties, type KeyboardEvent, type PointerEvent, memo, useRef } from "react";
import type { OnDisk } from "./api";

export interface Live {
  state: "queued" | "active" | "failed";
  /** 0 to 1 */
  progress: number;
  message?: string;
}

interface Props {
  chapters: string[];
  onDisk: Record<string, OnDisk>;
  live: Record<string, Live>;
  selected: Set<string>;
  onSelect: (selected: Set<string>) => void;
}

const describe = (disk: OnDisk | undefined, live: Live | undefined) => {
  if (live?.state === "active") return `en cours, ${Math.round(live.progress * 100)} %`;
  if (live?.state === "queued") return "en attente";
  if (live?.state === "failed") return `échec. ${live.message ?? ""}`;
  if (disk === "done") return "téléchargé";
  if (disk === "partial") return "incomplet";
  return "pas téléchargé";
};

/** Every chapter of the book as one cell. Click toggles, dragging paints a run of chapters. */
export function ChapterMap({ chapters, onDisk, live, selected, onSelect }: Props) {
  const drag = useRef<{ from: number; add: boolean; base: Set<string> } | null>(null);
  const anchor = useRef(0);

  const paint = (to: number) => {
    if (!drag.current) return;
    const { from, add, base } = drag.current;
    const next = new Set(base);
    for (const chapter of chapters.slice(Math.min(from, to), Math.max(from, to) + 1)) {
      if (add) next.add(chapter);
      else next.delete(chapter);
    }
    onSelect(next);
  };

  const cellIndex = (target: Element | null) => {
    const index = target?.closest<HTMLElement>("[data-index]")?.dataset.index;
    return index === undefined ? null : Number(index);
  };

  const begin = (index: number, extend: boolean) => {
    const from = extend ? anchor.current : index;
    drag.current = { from, add: extend || !selected.has(chapters[index]!), base: selected };
    if (!extend) anchor.current = index;
    paint(index);
  };

  const onPointerDown = (e: PointerEvent) => {
    const index = cellIndex(e.target as Element);
    if (index !== null && e.button === 0) begin(index, e.shiftKey);
  };

  const onPointerMove = (e: PointerEvent) => {
    if (!drag.current) return;
    if (e.buttons === 0) {
      drag.current = null;
      return;
    }
    const index = cellIndex(document.elementFromPoint(e.clientX, e.clientY));
    if (index !== null) paint(index);
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const index = cellIndex(e.target as Element);
    if (index === null) return;
    if (e.key === " " || e.key === "Enter") {
      e.preventDefault();
      begin(index, e.shiftKey);
      drag.current = null;
      return;
    }
    const columns = getComputedStyle(e.currentTarget).gridTemplateColumns.split(" ").length;
    const steps: Record<string, number> = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -columns,
      ArrowDown: columns,
      Home: -index,
      End: chapters.length - 1 - index,
    };
    const step = steps[e.key];
    if (step === undefined) return;
    e.preventDefault();
    const next = e.currentTarget.children[index + step] as HTMLElement | undefined;
    if (!next) return;
    e.currentTarget.querySelector<HTMLElement>("[tabindex='0']")?.setAttribute("tabindex", "-1");
    next.tabIndex = 0;
    next.focus();
  };

  return (
    <div
      className="map"
      role="group"
      aria-label="Chapitres"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={() => {
        drag.current = null;
      }}
      onKeyDown={onKeyDown}
    >
      {chapters.map((chapter, index) => (
        <Cell
          key={chapter}
          index={index}
          chapter={chapter}
          selected={selected.has(chapter)}
          state={live[chapter]?.state ?? onDisk[chapter] ?? "none"}
          progress={live[chapter]?.progress ?? 0}
          description={describe(onDisk[chapter], live[chapter])}
        />
      ))}
    </div>
  );
}

interface CellProps {
  index: number;
  chapter: string;
  selected: boolean;
  state: OnDisk | Live["state"] | "none";
  progress: number;
  description: string;
}

const Cell = memo(function Cell({ index, chapter, selected, state, progress, description }: CellProps) {
  return (
    <button
      type="button"
      className="cell"
      data-index={index}
      data-state={state}
      tabIndex={index === 0 ? 0 : -1}
      aria-pressed={selected}
      aria-label={`Chapitre ${chapter}, ${description}`}
      title={`Chapitre ${chapter}, ${description}`}
      style={{ "--fill": progress } as CSSProperties}
    >
      {chapter}
    </button>
  );
});
