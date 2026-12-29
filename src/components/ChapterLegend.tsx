import { type ChapterState, stateNames } from "../utils/chapterState";

const shown: ChapterState[] = ["none", "done", "partial", "queued", "active", "failed"];

export function ChapterLegend() {
  return (
    <ul className="legend" aria-label="Légende">
      {shown.map((state) => (
        <li key={state}>
          <span className="legend__swatch" data-state={state} />
          {stateNames[state]}
        </li>
      ))}
    </ul>
  );
}
