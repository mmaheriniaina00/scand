import type { Hit } from "../api";

/** One manga, with the sites that have it. */
export interface Result {
  title: string;
  hits: Hit[];
}

/** Letters and digits only: "One-Piece" and "one piece " are the same manga. */
const simplify = (text: string) =>
  text
    .normalize("NFD")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]/gu, "");

/** Groups what the sites found by manga, the titles closest to the query first. */
export function groupHits(hits: Hit[], query: string): Result[] {
  const results = new Map<string, Result>();
  for (const hit of hits) {
    const key = simplify(hit.title);
    const result = results.get(key);
    if (result) result.hits.push(hit);
    else results.set(key, { title: hit.title, hits: [hit] });
  }

  const wanted = simplify(query);
  const distance = ([title]: [string, Result]) => {
    if (title === wanted) return 0;
    if (title.startsWith(wanted)) return 1;
    return title.includes(wanted) ? 2 : 3;
  };
  return [...results].sort((a, b) => distance(a) - distance(b)).map(([, result]) => result);
}

/** "https://…" or "lelscan.net/one-piece": an address rather than a title. */
export const isLink = (text: string) => /^\s*(https?:\/\/|[\w-]+(\.[\w-]+)+\/)\S*\s*$/i.test(text);
