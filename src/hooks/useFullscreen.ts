import { useCallback, useEffect, useState } from "react";
import { setFullscreen } from "../api";

/** Fullscreen for as long as the component is there. */
export function useFullscreen() {
  const [fullscreen, setOn] = useState(false);

  useEffect(() => {
    if (!fullscreen) return;
    void setFullscreen(true);
    return () => void setFullscreen(false);
  }, [fullscreen]);

  return { fullscreen, toggle: useCallback(() => setOn((on) => !on), []) };
}
