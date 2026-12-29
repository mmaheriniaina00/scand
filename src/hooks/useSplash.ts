import { useLayoutEffect } from "react";

/**
 * Takes away the loading page of index.html once there is something to show. It is not a
 * component because it is on screen before React, and its animation must not start again.
 */
export function useSplash(loading: boolean) {
  useLayoutEffect(() => {
    if (!loading) document.getElementById("splash")?.remove();
  }, [loading]);
}
