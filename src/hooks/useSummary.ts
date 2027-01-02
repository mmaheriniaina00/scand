import { useEffect, useRef, useState } from "react";
import { loadSummary } from "../api";
import { keepPunctuation } from "../utils/text";

/**
 * The summary of a manga, from the URL of a search result or of a book. It is asked once `frame`
 * is in sight, as it takes a request to the site.
 */
export function useSummary<T extends Element>(url: string) {
  const frame = useRef<T>(null);
  const [summary, setSummary] = useState("");

  useEffect(() => {
    let stale = false;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect();
      loadSummary(url).then(
        (text) => !stale && setSummary(keepPunctuation(text ?? "")),
        // A manga is as useful without it
        () => {},
      );
    });
    observer.observe(frame.current!);
    return () => {
      stale = true;
      observer.disconnect();
    };
  }, [url]);

  return { frame, summary };
}
