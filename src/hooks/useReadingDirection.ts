import { useState } from "react";

const storageKey = "reading-direction";

/** Right to left as in Japan, unless the user prefers the other way, for webtoons for example. */
export function useReadingDirection() {
  const [rightToLeft, setRightToLeft] = useState(() => localStorage.getItem(storageKey) !== "ltr");

  const toggle = () => {
    localStorage.setItem(storageKey, rightToLeft ? "ltr" : "rtl");
    setRightToLeft(!rightToLeft);
  };

  return { rightToLeft, toggle };
}
