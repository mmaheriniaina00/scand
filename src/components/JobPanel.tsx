import { Accordion, AccordionItem, Button, InlineNotification, ProgressBar } from "@carbon/react";
import { type IconProps, StopIcon, XIcon } from "@phosphor-icons/react";
import { unitNames } from "../api";
import { type Job, isRunning, summarise } from "../utils/job";
import { capitalize, plural } from "../utils/text";

const StopFilled = (props: IconProps) => <StopIcon weight="fill" {...props} />;

interface Props {
  job: Job;
  onCancel: () => void;
  onDismiss: () => void;
}

export function JobPanel({ job, onCancel, onDismiss }: Props) {
  const { status, progress, failed } = summarise(job);
  const running = isRunning(job);
  const unit = unitNames[job.unit];

  return (
    <section className="job" aria-label="Téléchargement">
      <div className="job__line">
        <strong>{job.title}</strong>
        <span role="status">{status}</span>
        {running ? (
          <Button kind="ghost" size="sm" renderIcon={StopFilled} disabled={job.bundling} onClick={onCancel}>
            Arrêter
          </Button>
        ) : (
          <Button kind="ghost" size="sm" renderIcon={XIcon} onClick={onDismiss}>
            Fermer
          </Button>
        )}
      </div>
      {running && <ProgressBar hideLabel size="small" label="Progression du téléchargement" value={progress} max={1} />}
      {job.error && (
        <InlineNotification
          kind="error"
          lowContrast
          hideCloseButton
          title="Erreur"
          subtitle={job.error}
          statusIconDescription="Erreur"
        />
      )}
      {failed.length > 0 && (
        <Accordion size="sm">
          <AccordionItem title={`${plural(failed.length, unit)} en échec`}>
            <ul className="job__failures">
              {failed.map(({ chapter, message }) => (
                <li key={chapter}>
                  {capitalize(unit)} {chapter} : {message}
                </li>
              ))}
            </ul>
          </AccordionItem>
        </Accordion>
      )}
    </section>
  );
}
