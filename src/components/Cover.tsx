import { useLayoutEffect, useRef, useState } from "react";
import { coverUrl } from "../api";

interface Props {
  /** URL of a book or of a search result. */
  url: string;
  title: string;
}

/** The cover next to a title, so hidden from screen readers. Shows the initial when there is none. */
export function Cover({ url, title }: Props) {
  const [missing, setMissing] = useState(false);
  const frame = useRef<HTMLSpanElement>(null);
  /** In pixels of the screen, for an image that needs no scaling. */
  const [width, setWidth] = useState(0);

  useLayoutEffect(() => setWidth(Math.round(frame.current!.clientWidth * window.devicePixelRatio)), []);

  return (
    <span ref={frame} className="cover" aria-hidden="true">
      {missing
        ? title.charAt(0)
        : width > 0 && <img src={coverUrl(url, width)} alt="" loading="lazy" onError={() => setMissing(true)} />}
    </span>
  );
}
