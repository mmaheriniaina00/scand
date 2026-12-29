import { Button, Form, InlineLoading, TextInput } from "@carbon/react";
import { PlusIcon } from "@phosphor-icons/react";
import { type FormEvent, useState } from "react";
import { useTask } from "../hooks/useTask";

export function AddBookForm({ onAdd }: { onAdd: (url: string) => Promise<void> }) {
  const [url, setUrl] = useState("");
  const { busy, error, run, clearError } = useTask();

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (await run(() => onAdd(url))) setUrl("");
  };

  return (
    <Form className="add-book" onSubmit={submit}>
      <TextInput
        id="url"
        labelText="Lien du manga"
        placeholder="https://"
        spellCheck={false}
        value={url}
        invalid={Boolean(error)}
        invalidText={error}
        onChange={(e) => {
          setUrl(e.target.value);
          clearError();
        }}
      />
      {busy ? (
        <InlineLoading className="add-book__busy" description="Lecture du site…" iconDescription="Chargement" />
      ) : (
        <Button type="submit" size="md" renderIcon={PlusIcon} disabled={!url.trim()}>
          Ajouter
        </Button>
      )}
    </Form>
  );
}
