import { useEffect, useMemo, useState } from "react";
import * as api from "../api";
import type { Hit, Site } from "../api";
import { isLink, sortHits } from "../utils/search";

/** Time without typing before the site is asked. */
const PAUSE = 350;
const MIN_LENGTH = 2;

interface Answer {
  /** What was asked. Empty while there is no answer. */
  query: string;
  site?: Site;
  hits: Hit[];
  error: string;
}

const nothing: Answer = { query: "", hits: [], error: "" };

/** Looks for a title on the site of the settings while the user types. */
export function useSearch(site: Site | undefined) {
  const [text, setText] = useState("");
  const [answer, setAnswer] = useState(nothing);
  const query = text.trim();
  const link = isLink(text);
  const searchable = !link && query.length >= MIN_LENGTH;

  useEffect(() => {
    if (!searchable || !site) return setAnswer(nothing);
    let stale = false;
    const settle = (part: Partial<Answer>) => {
      if (!stale) setAnswer({ ...nothing, query, site, ...part });
    };

    const timer = setTimeout(() => {
      setAnswer(nothing);
      api.search(site, query).then(
        (hits) => settle({ hits }),
        (reason) => settle({ error: String(reason) }),
      );
    }, PAUSE);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [query, searchable, site]);

  const hits = useMemo(() => sortHits(answer.hits, answer.query), [answer]);
  const answered = answer.query === query && answer.site === site;

  return {
    text,
    setText,
    /** The text is an address to open, not a title to look for. */
    link,
    hits,
    error: answer.error,
    pending: searchable && !answered,
    finished: searchable && answered,
  };
}

export type Search = ReturnType<typeof useSearch>;
