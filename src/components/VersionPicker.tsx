import { Button, InlineNotification } from "@carbon/react";
import type { OpenManga } from "../hooks/useOpenManga";

/** The choice between the versions of a manga, if there is one to make, and what went wrong. */
export function VersionPicker({ manga }: { manga: OpenManga }) {
  return (
    <>
      {manga.versions.length > 0 && (
        <div className="versions" role="group" aria-label="Version">
          <p>Quelle version ?</p>
          {manga.versions.map((version) => (
            <Button
              key={version.url}
              kind="tertiary"
              size="sm"
              disabled={manga.busy}
              onClick={() => manga.openVersion(version.url)}
            >
              {version.name}
            </Button>
          ))}
        </div>
      )}
      {manga.error && (
        <InlineNotification
          kind="error"
          lowContrast
          hideCloseButton
          title="Erreur"
          subtitle={manga.error}
          statusIconDescription="Erreur"
        />
      )}
    </>
  );
}
