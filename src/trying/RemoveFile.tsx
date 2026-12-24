import { useEffect, useState } from "react";
import type { Notice } from "../App";
import { listPacks, type Pack, type PackFile } from "../api";
import { neededBy } from "../contentApi";
import { downloads } from "../downloads/downloads";
import { size } from "../history/words";
import { Dialog, Status } from "../ui";
import * as api from "./api";
import { list, touched } from "./removal";
import "./trying.css";

/** Asks before a file is removed, or before a trial is undone. */
export function RemoveFile(props: {
  pack: Pack;
  file: Pick<PackFile, "path" | "title">;
  /** Ends a trial: what the mod brought goes too, and it only asks if there is something to know. */
  undo?: boolean;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
  onClose: () => void;
}) {
  const { pack, file, undo = false, onChange, onNotice, onError, onClose } = props;
  const [found, setFound] = useState<api.Removal | null>(null);
  const [failed, setFailed] = useState("");
  const [withExtras, setWithExtras] = useState(true);
  /** Nothing until the player chooses. */
  const [backUp, setBackUp] = useState<boolean | null>(null);

  const own = pack.files.find((f) => f.path === file.path);
  const dependents = own ? neededBy(pack, own).map((f) => f.title) : [];
  const titles = found?.extras.map((p) => pack.files.find((f) => f.path === p)?.title ?? p) ?? [];

  function remove(removal: api.Removal | null, saveWorlds: boolean) {
    onClose();
    const paths = [file.path, ...(withExtras ? (removal?.extras ?? []) : [])];
    const worlds = removal && saveWorlds ? touched(removal, paths).worlds : [];
    const folders = worlds.map((w) => w.folder);
    downloads.run({
      label: `Removing ${file.title}`,
      pack,
      hide: "at first",
      work: (onStep) => api.removeFiles(pack.id, paths, folders, onStep),
      done: (changed) => {
        onChange(changed);
        const others = withExtras && titles.length ? ` and ${titles.length} more` : "";
        const saved = worlds.length ? ` ${list(worlds.map((w) => w.name))} backed up.` : "";
        onNotice({ text: `${undo ? "Undone. " : ""}Removed ${file.title}${others}.${saved}` });
      },
      failed: (error) => {
        onError(error);
        // Some of the files may be gone already.
        listPacks().then(
          (now) => {
            const changed = now.packs.find((p) => p.id === pack.id);
            if (changed) onChange(changed);
          },
          () => {},
        );
      },
    });
  }

  useEffect(() => {
    let current = true;
    api.checkRemoval(pack.id, file.path).then(
      (result) => current && setFound(result),
      (error) => current && setFailed(String(error)),
    );
    return () => {
      current = false;
    };
  }, [pack.id, file.path]);

  const nothingToAsk = undo && found?.worlds.length === 0 && dependents.length === 0;
  useEffect(() => {
    if (nothingToAsk) remove(found, false);
    // Only once, when it is clear that there is nothing to ask.
  }, [nothingToAsk]);

  const { worlds, loses } = found
    ? touched(found, [file.path, ...(withExtras ? found.extras : [])])
    : { worlds: [], loses: false };
  const saving = backUp ?? loses;
  const action = undo ? "Undo" : "Remove";
  return (
    <Dialog title={`${action} ${file.title}?`} onClose={onClose}>
      <div className="removal">
        {dependents.length > 0 && <p>{list(dependents)} won't work without it.</p>}
        {!found && !failed && <p role="status">Checking your worlds…</p>}
        {failed && <p className="error">Your worlds couldn't be checked. {failed}</p>}
        {titles.length > 0 &&
          (undo ? (
            <p>Also removes {list(titles)}.</p>
          ) : (
            <label>
              <input
                type="checkbox"
                checked={withExtras}
                onChange={(e) => setWithExtras(e.target.checked)}
              />
              <span>Also remove {list(titles)}. Nothing else needs {titles.length > 1 ? "them" : "it"}.</span>
            </label>
          ))}
        {worlds.length > 0 && (
          <section>
            {loses ? (
              <Status kind="careful" text="Your worlds will lose things" />
            ) : (
              <strong>Your worlds</strong>
            )}
            <p>
              You played {list(worlds.map((w) => w.name))} with it.
              {loses && " Its blocks and items disappear there."}
            </p>
            <label>
              <input
                type="checkbox"
                checked={saving}
                onChange={(e) => setBackUp(e.target.checked)}
              />
              <span>
                Back up {worlds.length > 1 ? `these ${worlds.length} worlds` : "this world"} first (
                {size(worlds.reduce((sum, w) => sum + w.size, 0))})
              </span>
            </label>
          </section>
        )}
      </div>
      <div className="buttons">
        <button onClick={onClose}>
          Cancel
        </button>
        <button
          className="danger"
          disabled={!found && !failed}
          onClick={() => remove(found, saving)}
        >
          {action}
        </button>
      </div>
    </Dialog>
  );
}
