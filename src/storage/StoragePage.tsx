import { useCallback, useState } from "react";
import type { Notice } from "../App";
import { useFresh } from "../history/HistoryPage";
import { size, when } from "../history/words";
import { Glyph } from "../icons";
import { Confirm, Progress } from "../ui";
import * as api from "./api";
import { chosenBackups, lastCopies } from "./choosing";
import "./storage.css";

const count = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;
const sum = (all: { size: number }[]) => all.reduce((total, one) => total + one.size, 0);

const IN_BIN = "They are in the Recycle Bin. Empty that to get the space back.";

/** What takes up space, and ways to get some back. */
export function StoragePage(props: {
  onBack: () => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { onNotice, onError } = props;
  const [packs, refresh] = useFresh(api.storage, onError);
  // Without the official launcher there are no versions to clean up either.
  const loadVersions = useCallback(() => api.unusedVersions().catch(() => []), []);
  const [versions, refreshVersions] = useFresh(loadVersions, onError);
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const [asking, setAsking] = useState<"backups" | "versions" | null>(null);
  const [busy, setBusy] = useState(false);

  const picked = chosenBackups(packs ?? [], chosen);
  const lost = lastCopies(packs ?? [], chosen);

  function choose(ids: string[], on: boolean) {
    const next = new Set(chosen);
    for (const id of ids) {
      if (on) next.add(id);
      else next.delete(id);
    }
    setChosen(next);
  }

  async function work(job: () => Promise<void>, done: string) {
    setAsking(null);
    setBusy(true);
    try {
      await job();
      onNotice({ text: `${done} ${IN_BIN}`, stay: true });
    } catch (error) {
      onError(error);
    } finally {
      setBusy(false);
      void refresh();
      void refreshVersions();
    }
  }

  const deleteBackups = () =>
    work(
      async () => {
        for (const pack of packs ?? []) {
          const mine = picked.filter((p) => p.pack.id === pack.id).map((p) => p.backup.id);
          if (mine.length) await api.deleteBackups(pack.id, mine);
        }
        setChosen(new Set());
      },
      `${count(picked.length, "backup")} deleted.`,
    );
  const deleteVersions = () =>
    work(
      () => api.deleteVersions((versions ?? []).map((v) => v.id)),
      `${count(versions?.length ?? 0, "loader version")} deleted.`,
    );

  return (
    <>
      <button className="quiet back" onClick={props.onBack}>
        <Glyph name="back" />
        Settings
      </button>
      <div className="heading storage-heading">
        <div>
          <h1>Storage</h1>
          <p>
            {packs &&
              `Your packs and their backups use ${size(sum(packs))}. A mod that is in more than one backup takes up space once.`}
          </p>
        </div>
        <button
          className="danger"
          disabled={picked.length === 0 || busy}
          onClick={() => setAsking("backups")}
        >
          {picked.length === 0
            ? "Delete backups"
            : `Delete ${count(picked.length, "backup")} (${size(sum(picked.map((p) => p.backup)))})`}
        </button>
      </div>
      {!packs && <Progress label="Measuring your packs" step={null} />}
      {busy && <Progress label="Deleting" step={null} />}
      {packs?.length === 0 && <p className="none">You have no packs yet.</p>}
      <div className="stored">
        {packs?.map((pack) => (
          <Stored key={pack.id} pack={pack} chosen={chosen} busy={busy} onChoose={choose} />
        ))}
      </div>
      {versions && versions.length > 0 && (
        <section className="stored-versions">
          <div className="heading">
            <div>
              <h2>Loader versions no pack uses</h2>
              <p>
                Packyard put these in the Minecraft Launcher's folder for packs that have changed or
                are gone. If a pack needs one again, it comes back when you press Play.
              </p>
            </div>
            <button disabled={busy} onClick={() => setAsking("versions")}>
              Delete {versions.length === 1 ? "it" : `all ${versions.length}`} ({size(sum(versions))}
              )
            </button>
          </div>
          <ul className="plain">
            {versions.map((v) => (
              <li key={v.id}>{v.id}</li>
            ))}
          </ul>
        </section>
      )}
      {asking === "backups" && (
        <Confirm
          title={`Delete ${count(picked.length, "backup")}?`}
          text={
            (picked.length === 1 ? "It moves" : "They move") +
            " to the Recycle Bin. You can't go back to a deleted backup in Packyard." +
            (lost.length
              ? ` Careful: this is the last copy of ${lost
                  .map((l) => `${l.world} (${l.pack})`)
                  .join(", ")}.`
              : "")
          }
          action={picked.length === 1 ? "Delete backup" : "Delete backups"}
          onConfirm={() => void deleteBackups()}
          onClose={() => setAsking(null)}
        />
      )}
      {asking === "versions" && versions && (
        <Confirm
          title="Delete unused loader versions?"
          text={`${versions.map((v) => v.id).join(", ")} ${
            versions.length === 1 ? "moves" : "move"
          } to the Recycle Bin. Your packs and worlds stay as they are.`}
          action="Delete versions"
          onConfirm={() => void deleteVersions()}
          onClose={() => setAsking(null)}
        />
      )}
    </>
  );
}

function Stored(props: {
  pack: api.StoredPack;
  chosen: ReadonlySet<string>;
  busy: boolean;
  onChoose: (ids: string[], on: boolean) => void;
}) {
  const { pack, chosen } = props;
  const rest = pack.size - pack.mods - pack.worlds - pack.backups_size;
  const parts = [
    { name: "Mods", size: pack.mods, kind: "mods" },
    { name: "Worlds", size: pack.worlds, kind: "worlds" },
    { name: "Backups", size: pack.backups_size, kind: "backups" },
    { name: "Other", size: Math.max(0, rest), kind: "other" },
  ].filter((part) => part.size > 0);
  const automatic = pack.backups.filter((b) => !b.by_hand).map((b) => b.id);
  const all = automatic.length > 0 && automatic.every((id) => chosen.has(id));

  return (
    <section className="stored-pack" aria-label={pack.name}>
      <div className="stored-name">
        <h2>{pack.name}</h2>
        <strong>{size(pack.size)}</strong>
      </div>
      <div className="stored-bar" aria-hidden>
        {parts.map((part) => (
          <span key={part.kind} className={`part-${part.kind}`} style={{ flexGrow: part.size }} />
        ))}
      </div>
      <ul className="stored-parts">
        {parts.map((part) => (
          <li key={part.kind} className={`part-${part.kind}`}>
            {part.name} {size(part.size)}
          </li>
        ))}
      </ul>
      {pack.backups.length > 0 && (
        <details>
          <summary>{count(pack.backups.length, "backup")}</summary>
          {automatic.length > 0 && (
            <button onClick={() => props.onChoose(automatic, !all)} disabled={props.busy}>
              {all ? "Choose none" : "Choose all automatic ones"}
            </button>
          )}
          <ul className="stored-backups">
            {pack.backups.map((b) => (
              <li key={b.id}>
                <label>
                  <input
                    type="checkbox"
                    checked={chosen.has(b.id)}
                    disabled={props.busy}
                    onChange={(e) => props.onChoose([b.id], e.target.checked)}
                  />
                  <span className="what">
                    <strong>
                      {b.world ?? "Whole pack"}, {when(b.created)}
                    </strong>
                    <span>{b.reason}</span>
                    {b.gone_worlds.length > 0 && (
                      <span className="careful">
                        Has {b.gone_worlds.join(", ")}, which {b.gone_worlds.length === 1 ? "is" : "are"}{" "}
                        no longer in the pack
                      </span>
                    )}
                  </span>
                  <span>{size(b.size)}</span>
                </label>
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}
