import { useCallback, useEffect, useState } from "react";
import { listPacks, type Pack } from "../api";
import { Dialog, Progress } from "../ui";
import * as api from "./api";
import { type SectionProps, useFresh } from "./HistoryPage";
import { Picture } from "./Picture";
import { size, when } from "./words";

export function Worlds({ pack, onNotice, onError }: SectionProps) {
  const load = useCallback(() => api.listWorlds(pack.id), [pack.id]);
  const [worlds, refresh] = useFresh(load, onError);
  const [openFolder, setOpenFolder] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  async function work(label: string, job: () => Promise<string>) {
    setOpenFolder(null);
    setBusy(label);
    try {
      onNotice({ text: await job() });
    } catch (error) {
      onError(error);
    } finally {
      setBusy(null);
      void refresh();
    }
  }

  const open = worlds?.find((w) => w.folder === openFolder);
  const here = worlds?.filter((w) => w.here) ?? [];
  const gone = worlds?.filter((w) => !w.here) ?? [];

  const list = (some: api.World[]) => (
    <ul className="list world-list">
      {some.map((world) => (
        <li key={world.folder}>
          <div className="icon blank">
            {world.here ? (
              <Picture
                load={() => api.worldIcon(pack.id, world.folder)}
                of={`${world.folder} ${world.last_played}`}
                label=""
              >
                {[...world.name][0]?.toUpperCase()}
              </Picture>
            ) : (
              [...world.name][0]?.toUpperCase()
            )}
          </div>
          <div className="what">
            <strong>{world.name}</strong>
            <span>
              {[world.mode, world.minecraft && `Minecraft ${world.minecraft}`, size(world.size)]
                .filter(Boolean)
                .join(" · ")}
            </span>
            {world.last_played !== null && <span>Played {when(world.last_played)}</span>}
          </div>
          {world.here && (
            <button
              aria-label={`Back up ${world.name}`}
              disabled={busy !== null}
              onClick={() =>
                void work(`Backing up ${world.name}`, async () => {
                  await api.backUpWorld(pack.id, world.folder);
                  return `${world.name} was backed up`;
                })
              }
            >
              Back up
            </button>
          )}
          <button
            aria-label={`${world.here ? "More for" : "Bring back"} ${world.name}`}
            disabled={busy !== null}
            onClick={() => setOpenFolder(world.folder)}
          >
            {world.here ? "More" : "Bring back"}
          </button>
        </li>
      ))}
    </ul>
  );

  return (
    <section className="history-section">
      <h2>Worlds</h2>
      {busy && <Progress label={busy} step={null} />}
      {here.length > 0 && list(here)}
      {worlds && here.length === 0 && (
        <p className="none">Worlds you make in this pack show up here.</p>
      )}
      {gone.length > 0 && (
        <>
          <p>No longer in this pack, but there is still a backup:</p>
          {list(gone)}
        </>
      )}
      {open && (
        <WorldDialog
          key={open.folder}
          pack={pack}
          world={open}
          work={work}
          onClose={() => setOpenFolder(null)}
        />
      )}
    </section>
  );
}

type Step =
  | { kind: "choose" }
  | { kind: "restore"; backup: api.WorldBackup }
  | { kind: "delete_backup"; backup: api.WorldBackup }
  | { kind: "copy" }
  | { kind: "delete" };

function WorldDialog(props: {
  pack: Pack;
  world: api.World;
  work: (label: string, job: () => Promise<string>) => Promise<void>;
  onClose: () => void;
}) {
  const { pack, world, work, onClose } = props;
  const [step, setStep] = useState<Step>({ kind: "choose" });
  const back = () => setStep({ kind: "choose" });

  if (step.kind === "restore") {
    const date = when(step.backup.created);
    return (
      <Question
        title={world.here ? `Go back to ${date}?` : `Bring ${world.name} back?`}
        text={
          world.here
            ? `${world.name} becomes what it was then. The world as it is now is kept as a backup, so you can undo this.`
            : `It comes back as it was on ${date}.`
        }
        action={world.here ? "Go back" : "Bring back"}
        onClose={back}
        onConfirm={() =>
          void work(world.here ? "Going back" : "Bringing it back", async () => {
            await api.restoreWorld(pack.id, world.folder, step.backup.id);
            return `${world.name} is back to how it was on ${date}`;
          })
        }
      />
    );
  }
  if (step.kind === "delete_backup") {
    return (
      <Question
        title="Delete this backup?"
        text={`The backup of ${world.name} from ${when(step.backup.created)} moves to the Recycle Bin.`}
        action="Delete backup"
        danger
        onClose={back}
        onConfirm={() =>
          void work("Deleting the backup", async () => {
            await api.deleteWorldBackup(pack.id, step.backup.id);
            return "The backup was moved to the Recycle Bin";
          })
        }
      />
    );
  }
  if (step.kind === "delete") {
    return (
      <Question
        title={`Delete ${world.name}?`}
        text="The world moves to the Recycle Bin, so you can still get it back. Its backups stay."
        action="Delete world"
        danger
        onClose={back}
        onConfirm={() =>
          void work(`Deleting ${world.name}`, async () => {
            await api.deleteWorld(pack.id, world.folder);
            return `${world.name} was moved to the Recycle Bin`;
          })
        }
      />
    );
  }
  if (step.kind === "copy") {
    return (
      <CopyWorld
        pack={pack}
        world={world}
        onClose={back}
        onCopy={(to) =>
          void work(`Copying ${world.name}`, async () => {
            await api.copyWorld(pack.id, world.folder, to.id);
            return `${world.name} was copied to ${to.name}`;
          })
        }
      />
    );
  }
  return (
    <Dialog title={world.name} onClose={onClose}>
      <h3>Backups</h3>
      {world.backups.length === 0 && <p>This world has no backups yet.</p>}
      <ul className="world-backups">
        {world.backups.map((backup) => (
          <li key={backup.id}>
            <div className="what">
              <strong>{when(backup.created)}</strong>
              <span>
                {backup.reason}
                {backup.of_pack && " · with the whole pack"}
              </span>
            </div>
            {!backup.of_pack && (
              <button
                className="quiet"
                aria-label={`Delete the backup of ${when(backup.created)}`}
                onClick={() => setStep({ kind: "delete_backup", backup })}
              >
                Delete
              </button>
            )}
            <button
              aria-label={`${world.here ? "Go back" : "Bring back"} to ${when(backup.created)}`}
              onClick={() => setStep({ kind: "restore", backup })}
            >
              {world.here ? "Go back" : "Bring back"}
            </button>
          </li>
        ))}
      </ul>
      <div className="buttons">
        {world.here && (
          <>
            <button className="quiet" onClick={() => setStep({ kind: "delete" })}>
              Delete world
            </button>
            <button onClick={() => setStep({ kind: "copy" })}>Copy to a pack</button>
          </>
        )}
        <button onClick={onClose}>Close</button>
      </div>
    </Dialog>
  );
}

function Question(props: {
  title: string;
  text: string;
  action: string;
  danger?: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <Dialog title={props.title} onClose={props.onClose}>
      <p>{props.text}</p>
      <div className="buttons">
        <button onClick={props.onClose}>Cancel</button>
        <button className={props.danger ? "danger" : "primary"} onClick={props.onConfirm}>
          {props.action}
        </button>
      </div>
    </Dialog>
  );
}

function CopyWorld(props: {
  pack: Pack;
  world: api.World;
  onCopy: (to: Pack) => void;
  onClose: () => void;
}) {
  const { pack, world } = props;
  const [packs, setPacks] = useState<Pack[] | null>(null);
  const [chosen, setChosen] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    listPacks().then(
      (list) => {
        const others = list.packs.filter((p) => p.id !== pack.id);
        setPacks(others);
        setChosen(others[0]?.id ?? "");
      },
      (e) => setError(String(e)),
    );
  }, [pack.id]);

  const to = packs?.find((p) => p.id === chosen);
  const from = world.minecraft ?? pack.minecraft;
  return (
    <Dialog title={`Copy ${world.name}`} onClose={props.onClose}>
      {packs?.length === 0 ? (
        <p>You have no other pack to copy it to.</p>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (to) props.onCopy(to);
          }}
        >
          <label>
            To this pack
            <select value={chosen} onChange={(e) => setChosen(e.target.value)}>
              {packs?.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.minecraft})
                </option>
              ))}
            </select>
          </label>
          <p>
            The world here stays as it is. In the copy, blocks and items from mods that the other
            pack doesn't have will disappear.
          </p>
          {to && to.minecraft !== from && (
            <p className="careful">
              This world is from Minecraft {from} and that pack uses {to.minecraft}. A newer
              Minecraft usually converts it, but an older one can break the copy.
            </p>
          )}
        </form>
      )}
      {error && <p className="error">{error}</p>}
      <div className="buttons">
        <button onClick={props.onClose}>Cancel</button>
        <button className="primary" disabled={!to} onClick={() => to && props.onCopy(to)}>
          Copy world
        </button>
      </div>
    </Dialog>
  );
}
