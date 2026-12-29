import { useEffect, useMemo, useState } from "react";
import * as api from "../api";
import type { Hit } from "../api";
import { groupHits, isLink } from "../utils/search";

/** Time without typing before the sites are asked. */
const PAUSE = 350;
const MIN_LENGTH = 2;

interface Answers {
  query: string;
  hits: Hit[];
  errors: string[];
  /** Sites that have not answered yet. */
  waiting: number;
}

const nothing: Answers = { query: "", hits: [], errors: [], waiting: 0 };

/** Looks for a title on every site while the user types. Results show as each site answers. */
export function useSearch() {
  const [text, setText] = useState("");
  const [answers, setAnswers] = useState(nothing);
  const query = text.trim();
  const link = isLink(text);
  const searchable = !link && query.length >= MIN_LENGTH;

  useEffect(() => {
    if (!searchable) return setAnswers(nothing);
    let stale = false;
    const settle = (change: (all: Answers) => Partial<Answers>) => {
      if (!stale) setAnswers((all) => ({ ...all, ...change(all), waiting: all.waiting - 1 }));
    };

    const timer = setTimeout(() => {
      setAnswers({ ...nothing, query, waiting: api.sites.length });
      for (const site of api.sites) {
        api.search(site, query).then(
          (hits) => settle((all) => ({ hits: [...all.hits, ...hits] })),
          (reason) => settle((all) => ({ errors: [...all.errors, String(reason)] })),
        );
      }
    }, PAUSE);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [query, searchable]);

  const results = useMemo(() => groupHits(answers.hits, answers.query), [answers.hits, answers.query]);

  return {
    text,
    setText,
    /** The text is an address to open, not a title to look for. */
    link,
    results,
    errors: answers.errors,
    pending: searchable && (answers.query !== query || answers.waiting > 0),
    finished: searchable && answers.query === query && answers.waiting === 0,
  };
}

export type Search = ReturnType<typeof useSearch>;
