import type { Hit } from "../api";

/** Letters and digits only: "One-Piece" and "one piece " are the same manga. */
const simplify = (text: string) =>
  text
    .normalize("NFD")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]/gu, "");

/** The titles closest to the query first, else in the order of the site. */
export function sortHits(hits: Hit[], query: string): Hit[] {
  const wanted = simplify(query);
  const distance = (hit: Hit) => {
    const title = simplify(hit.title);
    if (title === wanted) return 0;
    if (title.startsWith(wanted)) return 1;
    return title.includes(wanted) ? 2 : 3;
  };
  return hits.toSorted((a, b) => distance(a) - distance(b));
}

/** "https://…" or "scan-vf.net/one_piece": an address rather than a title. */
export const isLink = (text: string) => /^\s*(https?:\/\/|[\w-]+(\.[\w-]+)+\/)\S*\s*$/i.test(text);
