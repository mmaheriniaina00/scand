import { type RefObject, useLayoutEffect, useState } from "react";

export interface PixelSize {
  width: number;
  height: number;
}

/** Time without a change before a new size counts, while the window is being resized. */
const PAUSE = 150;

/** Size of an element in pixels of the screen, for images that need no scaling. */
export function usePixelSize(element: RefObject<HTMLElement | null>) {
  const [size, setSize] = useState<PixelSize | null>(null);

  useLayoutEffect(() => {
    const target = element.current!;
    const measure = () => {
      const width = Math.floor(target.clientWidth * window.devicePixelRatio);
      const height = Math.floor(target.clientHeight * window.devicePixelRatio);
      setSize((old) => (old?.width === width && old.height === height ? old : { width, height }));
    };
    measure();
    let timer: number | undefined;
    const observer = new ResizeObserver(() => {
      clearTimeout(timer);
      timer = window.setTimeout(measure, PAUSE);
    });
    observer.observe(target);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
    };
  }, [element]);

  return size;
}
