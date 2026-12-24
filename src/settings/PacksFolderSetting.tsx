import { useCallback, useEffect, useState } from "react";
import { downloads, useJobs } from "../downloads/downloads";
import { isActive } from "../downloads/queue";
import { Dialog, Progress, Status } from "../ui";
import { Setting } from "./controls";
import * as api from "./packsFolderApi";

const MOVING = "packs-folder";

/** Where the packs are kept, which can be another drive. */
export function PacksFolderSetting(props: {
  onMoved: (text: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const { onMoved, onError } = props;
  const [now, setNow] = useState<api.PacksFolder | null>(null);
  const [next, setNext] = useState<api.NewPlace | null>(null);
  const job = useJobs().find((job) => job.task.key === MOVING && isActive(job));
  const moving = job !== undefined;

  const refresh = useCallback(() => api.packsFolder().then(setNow, onError), [onError]);
  // Again once a move is over.
  useEffect(() => void refresh(), [refresh, moving]);

  const choose = (choice: Promise<api.NewPlace | null>) => void choice.then(setNext, onError);

  function move({ folder, packs }: api.NewPlace) {
    setNext(null);
    downloads.run({
      label: packs > 0 ? "Opening other packs" : "Moving your packs",
      key: MOVING,
      work: (onStep) => api.movePacks(folder, onStep),
      done: () => onMoved(`Your packs are in ${folder} now`),
    });
  }

  return (
    <Setting
      title="Where your packs are"
      text="With their mods, worlds and backups. Choose another drive if this one gets full."
    >
      {now && <p className="folder">{now.folder}</p>}
      {now?.away && <Status kind="bad" text="This folder isn't there now. Connect its drive." />}
      {job ? (
        <Progress label={job.task.label} step={job.step} />
      ) : (
        <div className="buttons">
          <button disabled={!now} onClick={() => choose(api.choosePacksFolder())}>
            {now?.away ? "Choose where they are" : "Move them"}
          </button>
          {now && !now.usual && (
            <button onClick={() => choose(api.usualPacksFolder())}>
              {now.away ? "Start without them" : "Move them back"}
            </button>
          )}
        </div>
      )}
      {next && now && (
        <Dialog title={question(now, next)} onClose={() => setNext(null)}>
          <p>{explain(now, next)}</p>
          <div className="buttons">
            <button onClick={() => setNext(null)}>Cancel</button>
            <button className="primary" onClick={() => move(next)}>
              {next.packs > 0 ? "Use these packs" : now.away ? "Start without them" : "Move them"}
            </button>
          </div>
        </Dialog>
      )}
    </Setting>
  );
}

function question(now: api.PacksFolder, next: api.NewPlace) {
  if (next.packs > 0) return "Use the packs in this folder?";
  return now.away ? "Start without your packs?" : "Move your packs?";
}

function explain(now: api.PacksFolder, { folder, packs }: api.NewPlace) {
  const closed = "Keep Minecraft and the Minecraft Launcher closed until it's done.";
  if (packs > 0) {
    return `There ${packs === 1 ? "is 1 pack" : `are ${packs} packs`} in ${folder}. Packyard uses that folder from now on. ${closed}`;
  }
  if (now.away) {
    return `Packyard starts with an empty library in ${folder}. The packs on the other drive stay on it.`;
  }
  return `They move to ${folder}. To another drive, that can take a while. ${closed}`;
}
