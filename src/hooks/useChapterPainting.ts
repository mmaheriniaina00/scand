import { type KeyboardEvent, type PointerEvent, useRef } from "react";

const indexOf = (target: Element | null) => {
  const index = target?.closest<HTMLElement>("[data-index]")?.dataset.index;
  return index === undefined ? null : Number(index);
};

/**
 * Selection among cells that carry `data-index`, laid out in one or more grids: a click toggles,
 * dragging paints a run, Shift extends from the last click, arrows move the focus. Returns the
 * handlers of the element around the grids.
 */
export function useChapterPainting(
  chapters: string[],
  selected: ReadonlySet<string>,
  onSelect: (selected: ReadonlySet<string>) => void,
) {
  const drag = useRef<{ from: number; add: boolean; base: ReadonlySet<string> } | null>(null);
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

  const begin = (index: number, extend: boolean) => {
    const from = extend ? anchor.current : index;
    drag.current = { from, add: extend || !selected.has(chapters[index]!), base: selected };
    if (!extend) anchor.current = index;
    paint(index);
  };

  const end = () => {
    drag.current = null;
  };

  const onPointerDown = (e: PointerEvent) => {
    const index = indexOf(e.target as Element);
    if (index !== null && e.button === 0) begin(index, e.shiftKey);
  };

  const onPointerMove = (e: PointerEvent) => {
    if (!drag.current) return;
    if (e.buttons === 0) return end();
    const index = indexOf(document.elementFromPoint(e.clientX, e.clientY));
    if (index !== null) paint(index);
  };

  const moveFocus = (root: HTMLElement, cell: HTMLElement, index: number, key: string) => {
    const columns = getComputedStyle(cell.parentElement!).gridTemplateColumns.split(" ").length;
    const steps: Record<string, number> = {
      ArrowLeft: -1,
      ArrowRight: 1,
      ArrowUp: -columns,
      ArrowDown: columns,
      Home: -index,
      End: chapters.length - 1 - index,
    };
    const step = steps[key];
    if (step === undefined) return false;
    const next = root.querySelector<HTMLElement>(`[data-index="${index + step}"]`);
    if (next) {
      root.querySelector("[data-index][tabindex='0']")?.setAttribute("tabindex", "-1");
      next.tabIndex = 0;
      next.focus();
    }
    return true;
  };

  const onKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    const index = indexOf(e.target as Element);
    if (index === null) return;
    if (e.key === " " || e.key === "Enter") {
      e.preventDefault();
      begin(index, e.shiftKey);
      end();
    } else if (moveFocus(e.currentTarget, e.target as HTMLElement, index, e.key)) {
      e.preventDefault();
    }
  };

  return { onPointerDown, onPointerMove, onPointerUp: end, onKeyDown };
}
