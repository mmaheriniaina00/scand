import {
  Button,
  Checkbox,
  FormGroup,
  InlineNotification,
  Modal,
  Select,
  SelectItem,
  SelectItemGroup,
  Stack,
} from "@carbon/react";
import { FolderOpenIcon } from "@phosphor-icons/react";
import { useState } from "react";
import { type Reader, type Settings, type Site, pickFolder, readerNames, saveSettings, siteNames, sites } from "../api";
import { useTask } from "../hooks/useTask";

interface Props {
  settings: Settings;
  onClose: () => void;
  onSaved: () => void;
}

type Option = "createCbz" | "singleCbz" | "deleteImagesAfterCbz" | "openFolderWhenDone";

export function SettingsModal({ settings, onClose, onSaved }: Props) {
  const [draft, setDraft] = useState(settings);
  const { busy, error, run } = useTask();
  const change = (part: Partial<Settings>) => setDraft((d) => ({ ...d, ...part }));

  const chooseFolder = () =>
    run(async () => {
      const outputDir = await pickFolder(draft.outputDir);
      if (outputDir) change({ outputDir });
    });

  const save = async () => {
    if (await run(() => saveSettings(draft))) onSaved();
  };

  const option = (key: Option) => ({
    id: key,
    checked: draft[key],
    onChange: () => change({ [key]: !draft[key] }),
  });

  return (
    <Modal
      open
      className="settings"
      size="sm"
      modalHeading="Réglages"
      closeButtonLabel="Fermer"
      primaryButtonText="Enregistrer"
      secondaryButtonText="Annuler"
      primaryButtonDisabled={busy}
      onRequestClose={onClose}
      onRequestSubmit={save}
    >
      <Stack gap={5}>
        <Select
          id="site"
          labelText="Site actif"
          helperText="La recherche se fait sur ce site. Les mangas déjà ajoutés gardent le leur."
          value={draft.site}
          onChange={(e) => change({ site: e.target.value as Site })}
        >
          {sites.map((site) => (
            <SelectItem key={site} value={site} text={siteNames[site]} />
          ))}
        </Select>

        <FormGroup legendText="Dossier de téléchargement">
          <div className="folder">
            <output title={draft.outputDir}>{draft.outputDir}</output>
            <Button kind="tertiary" size="sm" renderIcon={FolderOpenIcon} disabled={busy} onClick={chooseFolder}>
              Changer
            </Button>
          </div>
          <Checkbox labelText="Ouvrir le dossier à la fin du téléchargement" {...option("openFolderWhenDone")} />
        </FormGroup>

        <FormGroup legendText="Fichiers CBZ">
          <Checkbox labelText="Créer des fichiers CBZ" {...option("createCbz")} />
          <Checkbox
            labelText="Regrouper tous les chapitres d'un manga dans un seul CBZ"
            disabled={!draft.createCbz}
            {...option("singleCbz")}
          />
          <Checkbox
            labelText="Supprimer les images une fois le CBZ créé"
            disabled={!draft.createCbz}
            {...option("deleteImagesAfterCbz")}
          />
        </FormGroup>

        <Select
          id="reader"
          labelText="Appareil de lecture"
          helperText={readerHint(draft.reader)}
          value={draft.reader}
          disabled={!draft.createCbz}
          onChange={(e) => change({ reader: e.target.value as Reader })}
        >
          {Object.entries(readerNames).map(([brand, readers]) => (
            <SelectItemGroup key={brand} label={brand}>
              {readers.map(([reader, name]) => (
                <SelectItem key={reader} value={reader} text={name} />
              ))}
            </SelectItemGroup>
          ))}
        </Select>

        {error && (
          <InlineNotification
            kind="error"
            lowContrast
            hideCloseButton
            title="Erreur"
            subtitle={error}
            statusIconDescription="Erreur"
          />
        )}
      </Stack>
    </Modal>
  );
}

const readerHint = (reader: Reader) =>
  [
    "Les pages sont découpées et réduites pour cet écran.",
    reader.startsWith("kindle") && "Un PDF accompagne chaque CBZ, que les Kindle ne savent pas ouvrir.",
    "Les fichiers déjà créés ne changent pas.",
  ]
    .filter(Boolean)
    .join(" ");
