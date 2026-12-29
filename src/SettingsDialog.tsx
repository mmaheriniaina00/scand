import { useEffect, useRef, useState } from "react";
import { type Settings, pickFolder, saveSettings } from "./api";

/** Portrait screen sizes, in pixels. */
const readers: [name: string, width: number, height: number][] = [
  ["Kobo Nia", 758, 1024],
  ["Kobo Clara", 1072, 1448],
  ["Kobo Libra", 1264, 1680],
  ["Kobo Elipsa", 1404, 1872],
  ["Kobo Sage, Forma", 1440, 1920],
];

interface Props {
  settings: Settings;
  onClose: () => void;
  onSaved: () => void;
}

export function SettingsDialog({ settings, onClose, onSaved }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const [draft, setDraft] = useState(settings);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!ref.current?.open) ref.current?.showModal();
  }, []);

  const chooseFolder = async () => {
    try {
      const outputDir = await pickFolder(draft.outputDir);
      if (outputDir) setDraft((d) => ({ ...d, outputDir }));
    } catch (e) {
      setError(String(e));
    }
  };

  const save = async () => {
    try {
      await saveSettings(draft);
      onSaved();
    } catch (e) {
      setError(String(e));
    }
  };

  // A size set by hand in the library file stays selectable
  const known = readers.some(([, width, height]) => width === draft.readerWidth && height === draft.readerHeight);
  const screens = known ? readers : [...readers, ["Autre", draft.readerWidth, draft.readerHeight] as const];

  const toggle = (key: "createCbz" | "singleCbz" | "fitToReader" | "deleteImagesAfterCbz" | "openFolderWhenDone") => ({
    type: "checkbox",
    checked: draft[key],
    onChange: () => setDraft((d) => ({ ...d, [key]: !d[key] })),
  });

  return (
    <dialog ref={ref} className="settings" onClose={onClose} aria-labelledby="settings-title">
      <h2 id="settings-title">Réglages</h2>
      <div className="folder">
        <span>Dossier de téléchargement</span>
        <output title={draft.outputDir}>{draft.outputDir}</output>
        <button type="button" className="quiet" onClick={chooseFolder}>
          Changer de dossier
        </button>
      </div>
      <label>
        <input {...toggle("createCbz")} />
        Créer des fichiers CBZ
      </label>
      <label>
        <input {...toggle("singleCbz")} disabled={!draft.createCbz} />
        Regrouper tous les chapitres d'un manga dans un seul CBZ
      </label>
      <label>
        <input {...toggle("fitToReader")} disabled={!draft.createCbz} />
        Adapter les pages à une liseuse
      </label>
      {draft.createCbz && draft.fitToReader && (
        <div className="reader">
          <label htmlFor="reader">Écran</label>
          <select
            id="reader"
            value={`${draft.readerWidth}x${draft.readerHeight}`}
            aria-describedby="reader-hint"
            onChange={(e) => {
              const screen = screens[e.target.selectedIndex];
              if (screen) setDraft((d) => ({ ...d, readerWidth: screen[1], readerHeight: screen[2] }));
            }}
          >
            {screens.map(([name, width, height]) => (
              <option key={name} value={`${width}x${height}`}>
                {name} ({width} × {height})
              </option>
            ))}
          </select>
          <p id="reader-hint">
            Les longues images sont découpées en pages, puis réduites et centrées. Les CBZ déjà créés ne changent pas.
          </p>
        </div>
      )}
      <label>
        <input {...toggle("deleteImagesAfterCbz")} disabled={!draft.createCbz} />
        Supprimer les images une fois le CBZ créé
      </label>
      <label>
        <input {...toggle("openFolderWhenDone")} />
        Ouvrir le dossier à la fin du téléchargement
      </label>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="buttons">
        <button type="button" className="quiet" onClick={onClose}>
          Annuler
        </button>
        <button type="button" className="primary" onClick={save}>
          Enregistrer
        </button>
      </div>
    </dialog>
  );
}
