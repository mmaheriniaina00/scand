import { useState } from "react";
import { pageUrl } from "../api";
import type { PixelSize } from "../hooks/usePixelSize";

interface Props {
  url: string;
  chapter: string;
  page: number;
  pages: number;
  size: PixelSize;
  hidden: boolean;
}

/** The current page. Its neighbours are there too, but invisible, so that they show at once. */
export function ReadingPages({ url, chapter, page, pages, size, hidden }: Props) {
  const near = [page - 1, page, page + 1, page + 2].filter((n) => n >= 1 && n <= pages);
  return near.map((n) => (
    <Page
      key={`${chapter} ${n}`}
      src={pageUrl(url, chapter, n, size)}
      label={`Page ${n}`}
      visible={n === page && !hidden}
    />
  ));
}

function Page({ src, label, visible }: { src: string; label: string; visible: boolean }) {
  const [broken, setBroken] = useState(false);
  if (broken) {
    return visible && <p className="reading__broken">Cette page est illisible. Tu peux passer à la suivante.</p>;
  }
  return (
    <img
      className="reading__page"
      src={src}
      alt={label}
      decoding="sync"
      draggable={false}
      data-visible={visible}
      onError={() => setBroken(true)}
    />
  );
}
