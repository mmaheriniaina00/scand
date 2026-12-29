import { useEffect, useRef, useState } from "react";
import { type Reader, type Settings, pickFolder, readerNames, saveSettings } from "./api";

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

  const toggle = (key: "createCbz" | "singleCbz" | "deleteImagesAfterCbz" | "openFolderWhenDone") => ({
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
      <div className="reader">
        <label htmlFor="reader">Appareil de lecture</label>
        <select
          id="reader"
          value={draft.reader}
          disabled={!draft.createCbz}
          aria-describedby="reader-hint"
          onChange={(e) => setDraft((d) => ({ ...d, reader: e.target.value as Reader }))}
        >
          {Object.entries(readerNames).map(([brand, readers]) => (
            <optgroup key={brand} label={brand}>
              {readers.map(([reader, name]) => (
                <option key={reader} value={reader}>
                  {name}
                </option>
              ))}
            </optgroup>
          ))}
        </select>
        <p id="reader-hint">
          Les pages sont découpées et réduites pour cet écran.
          {draft.reader.startsWith("kindle") && " Un PDF accompagne chaque CBZ, que les Kindle ne savent pas ouvrir."}
          {" Les fichiers déjà créés ne changent pas."}
        </p>
      </div>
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
