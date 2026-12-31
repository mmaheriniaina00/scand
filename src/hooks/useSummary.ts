import { useEffect, useRef, useState } from "react";
import { loadSummary } from "../api";

/** The summary of a search result, asked once `frame` is in sight: it takes a request to the site. */
export function useSummary<T extends Element>(url: string) {
  const frame = useRef<T>(null);
  const [summary, setSummary] = useState("");

  useEffect(() => {
    let stale = false;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect();
      loadSummary(url).then(
        (text) => !stale && setSummary(text ?? ""),
        // A result is as useful without it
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
