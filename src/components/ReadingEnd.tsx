import { Button } from "@carbon/react";
import { DownloadSimpleIcon } from "@phosphor-icons/react";

interface Props {
  /** The word for a chapter in this book. */
  unit: string;
  chapter: string;
  /** The chapter that follows, which is not downloaded. None after the last one. */
  next: string | undefined;
  /** Why the chapter cannot be read, instead of having been read. */
  error: string;
  downloading: boolean;
  onDownload: (chapter: string) => void;
  onClose: () => void;
}

/** Shown in place of a page when there is nothing more to read. */
export function ReadingEnd({ unit, chapter, next, error, downloading, onDownload, onClose }: Props) {
  const nextMissing = !error && next !== undefined;
  let text = `C'est le dernier ${unit} disponible.`;
  if (error) text = error;
  else if (nextMissing) text = `Le ${unit} ${next} n'est pas encore téléchargé.`;

  return (
    <div className="reading__end">
      <h2>{error ? "Lecture impossible" : `Fin du ${unit} ${chapter}`}</h2>
      <p>{text}</p>
      <div className="reading__end-actions">
        {nextMissing && (
          <Button
            size="md"
            renderIcon={DownloadSimpleIcon}
            disabled={downloading}
            title={downloading ? "Un téléchargement est déjà en cours" : undefined}
            onClick={() => onDownload(next)}
          >
            Télécharger le {unit} {next}
          </Button>
        )}
        <Button kind="tertiary" size="md" onClick={onClose}>
          Revenir au manga
        </Button>
      </div>
    </div>
  );
}
