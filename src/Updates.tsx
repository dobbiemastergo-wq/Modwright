import { useCallback, useEffect, useState } from "react";
import type { Notice } from "./App";
import type { Pack, Step } from "./api";
import * as api from "./updateApi";
import { Dialog, Icon, Progress, Status } from "./ui";
import "./updates.css";

const verdicts = {
  safe: { kind: "safe", text: "Safe" },
  needs_a_look: { kind: "careful", text: "Needs a look" },
  would_break: { kind: "bad", text: "Would break" },
} as const;

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

const when = (backup: api.Backup) =>
  new Date(backup.created * 1000).toLocaleString("en-GB", {
    day: "numeric",
    month: "long",
    hour: "2-digit",
    minute: "2-digit",
  });

type Updating = ReturnType<typeof useUpdates>;

/** Everything about updates and backups that has to survive switching tabs. */
export function useUpdates(props: {
  pack: Pack;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack, onChange, onNotice, onError } = props;
  const [found, setFound] = useState<{ pack: Pack; report: api.UpdateReport } | null>(null);
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const [busy, setBusy] = useState<{ label: string; step: Step | null } | null>(null);
  const [run, setRun] = useState<api.LastRun | null>(null);
  const [backups, setBackups] = useState<api.Backup[]>([]);
  const [goingBack, setGoingBack] = useState<api.Backup | null>(null);

  const refresh = useCallback(async () => {
    try {
      setRun(await api.lastRun(pack.id));
      setBackups(await api.listBackups(pack.id));
    } catch (error) {
      onError(error);
    }
  }, [pack.id, onError]);

  // Other parts of the page make backups too, when they change the pack. And the
  // game runs outside the app, so look again when the player comes back.
  useEffect(() => {
    void refresh();
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [refresh, pack]);

  async function work(label: string, job: () => Promise<void>) {
    setBusy({ label, step: null });
    try {
      await job();
    } catch (error) {
      onError(error);
    } finally {
      setBusy(null);
      void refresh();
    }
  }

  return {
    // A report about an older state of the pack is worthless.
    report: found?.pack === pack ? found.report : null,
    chosen,
    busy,
    run,
    backups,
    refresh,
    goingBack,
    setGoingBack,
    toggle: (key: string) => {
      const next = new Set(chosen);
      if (!next.delete(key)) next.add(key);
      setChosen(next);
    },
    check: () =>
      work("Checking for updates", async () => {
        const label = "Downloading updates to check them";
        const report = await api.checkUpdates(pack.id, (step) => setBusy({ label, step }));
        setFound({ pack, report });
        setChosen(new Set(report.updates.filter((u) => u.risk === "safe").map((u) => u.key)));
      }),
    apply: () =>
      work("Backing up and updating", async () => {
        const { pack: updated } = await api.applyUpdates(pack.id, [...chosen]);
        onChange(updated);
        onNotice({
          text: "Updated. Press Play to see if it starts. If it crashes, you can undo it here.",
          stay: true,
        });
      }),
    backUp: () =>
      work("Making a backup", async () => {
        await api.backUp(pack.id);
        onNotice({ text: "The backup was made" });
      }),
    goBack: (backup: api.Backup, worlds: boolean) => {
      setGoingBack(null);
      return work("Going back", async () => {
        onChange(await api.restoreBackup(pack.id, backup.id, worlds));
        onNotice({ text: `${pack.name} is back to how it was on ${when(backup)}` });
      });
    },
  };
}

/** Shown on top of the pack, whatever tab is open. */
export function CrashReport({ updates }: { updates: Updating }) {
  const { run, busy } = updates;
  if (run?.state !== "crashed") return null;
  const [first, ...others] = run.suspects;
  return (
    <section className="crash" role="alert">
      <Status kind="bad" text="Crashed" />
      <h2>
        {run.reached_menu
          ? "The game started but crashed later, after your last update"
          : "The game didn't start after your last update"}
      </h2>
      <p>
        {first
          ? `The most likely cause is ${first.title}, which ${
              first.updated ? "was part of the update" : "wasn't part of the update"
            }.`
          : "The crash doesn't point at a mod."}
        {others.length > 0 && ` It could also be ${others.map((s) => s.title).join(" or ")}.`}
      </p>
      {run.details && (
        <details>
          <summary>Show the error</summary>
          <pre className="error-text">{run.details}</pre>
        </details>
      )}
      <div className="buttons">
        <button
          className="primary"
          disabled={busy !== null}
          onClick={() => updates.setGoingBack(run.backup)}
        >
          Undo that update
        </button>
      </div>
    </section>
  );
}

export function GoBack({ pack, updates }: { pack: Pack; updates: Updating }) {
  const backup = updates.goingBack;
  return backup && (
    <GoBackDialog key={backup.id} pack={pack} backup={backup} updates={updates} />
  );
}

function GoBackDialog(props: { pack: Pack; backup: api.Backup; updates: Updating }) {
  const { pack, backup, updates } = props;
  // Worlds that were opened in another Minecraft version may not open in this one.
  const other = backup.minecraft !== null && backup.minecraft !== pack.minecraft;
  const [worlds, setWorlds] = useState(other);
  const close = () => updates.setGoingBack(null);
  return (
    <Dialog title={`Go back to ${when(backup)}?`} onClose={close}>
      <p>
        The mods and their settings go back to how they were. The pack as it is now is backed up
        first.
      </p>
      {other && (
        <p>
          The pack goes back to Minecraft {backup.minecraft}.
          {backup.worlds.length > 0 &&
            ` Worlds you played in ${pack.minecraft} can break in it, so it's safest to put them back too.`}
        </p>
      )}
      {backup.worlds.length > 0 && (
        <label className="worlds">
          <input type="checkbox" checked={worlds} onChange={(e) => setWorlds(e.target.checked)} />
          <span>
            Also put {count(backup.worlds.length, "world")} back. Anything you did in{" "}
            {backup.worlds.join(", ")} since then is undone too.
          </span>
        </label>
      )}
      <div className="buttons">
        <button onClick={close}>Cancel</button>
        <button className="primary" onClick={() => void updates.goBack(backup, worlds)}>
          Go back
        </button>
      </div>
    </Dialog>
  );
}

export function Updates({ pack, updates }: { pack: Pack; updates: Updating }) {
  const { report, busy, chosen } = updates;
  return (
    <>
      <section className="update-section">
        {busy ? (
          <Progress label={busy.label} step={busy.step} />
        ) : report ? (
          <Report report={report} updates={updates} />
        ) : (
          <div className="empty">
            <h2>See what an update would do first</h2>
            <p>
              Modwright checks what every new version needs and what it clashes with. Nothing in your
              pack changes until you say so.
            </p>
            <button
              className="primary"
              disabled={pack.files.length === 0}
              onClick={() => void updates.check()}
            >
              Check for updates
            </button>
          </div>
        )}
      </section>
      {report && !busy && chosen.size > 0 && (
        <p className="none">Modwright backs up the pack and its worlds before it updates.</p>
      )}
      <Backups updates={updates} />
    </>
  );
}

function headline(updates: api.Update[]) {
  const of = (risk: api.Update["risk"]) => updates.filter((u) => u.risk === risk).length;
  const parts = [
    of("safe") && `${count(of("safe"), "update")} ${of("safe") === 1 ? "is" : "are"} safe`,
    of("needs_a_look") && `${of("needs_a_look")} ${of("needs_a_look") === 1 ? "needs" : "need"} a look`,
    of("would_break") && `${of("would_break")} would break your pack`,
  ].filter(Boolean);
  if (parts.length === 0) return "Everything is up to date";
  const text = parts.join(", ");
  return of("safe") ? text : text.replace(/^\d+/, (n) => count(Number(n), "update"));
}

function Report({ report, updates }: { report: api.UpdateReport; updates: Updating }) {
  const { chosen } = updates;
  // What needs attention comes first.
  const order = ["would_break", "needs_a_look", "safe"];
  const sorted = [...report.updates].sort((a, b) => order.indexOf(a.risk) - order.indexOf(b.risk));
  return (
    <>
      <div className="update-heading">
        <div>
          <h2>{headline(report.updates)}</h2>
          <p>
            This is based on the mods' own rules. Some mods clash without saying so, and those only
            show when you play.
          </p>
        </div>
        {sorted.some((u) => u.risk !== "would_break") ? (
          <button
            className="primary big"
            disabled={chosen.size === 0}
            onClick={() => void updates.apply()}
          >
            Update {chosen.size} selected
          </button>
        ) : (
          <button onClick={() => void updates.check()}>Check again</button>
        )}
      </div>
      {sorted.length > 0 && (
        <ul className="list update-list">
          {sorted.map((u) => (
            <li key={u.key}>
              <input
                type="checkbox"
                aria-label={`Update ${u.title}`}
                checked={chosen.has(u.key)}
                disabled={u.risk === "would_break"}
                onChange={() => updates.toggle(u.key)}
              />
              <Icon url={u.icon_url} title={u.title} />
              <div className="what">
                <strong>{u.title}</strong>
                <span>
                  {u.from ? `${u.from} to ${u.to}` : u.to}
                  {u.also_adds.length > 0 && ` · also adds ${u.also_adds.join(", ")}`}
                </span>
                {u.reasons.map((reason) => (
                  <span className="reason" key={reason}>
                    {reason}
                  </span>
                ))}
              </div>
              <Status {...verdicts[u.risk]} />
            </li>
          ))}
        </ul>
      )}
      {report.already_broken.length > 0 && (
        <details>
          <summary>{count(report.already_broken.length, "problem")} the pack already has</summary>
          <ul className="plain">
            {report.already_broken.map((text) => (
              <li key={text}>{text}</li>
            ))}
          </ul>
        </details>
      )}
      {report.unchecked.length > 0 && (
        <details>
          <summary>{count(report.unchecked.length, "file")} Modwright won't update</summary>
          <ul className="plain">
            {report.unchecked.map((m) => (
              <li key={m.title}>
                {m.title}: {m.reason}
              </li>
            ))}
          </ul>
        </details>
      )}
    </>
  );
}

const outcomes: Record<api.LastRun["state"], string> = {
  not_played: "You haven't played since.",
  playing: "The game is running now.",
  fine: "The game started fine after it.",
  crashed: "The game crashed after it.",
  unclear: "It isn't clear whether the game started.",
};

function Backups({ updates }: { updates: Updating }) {
  const { backups, run, busy } = updates;
  return (
    <section className="update-section">
      <div className="heading">
        <h2>Backups</h2>
        <button disabled={busy !== null} onClick={() => void updates.backUp()}>
          Back up now
        </button>
      </div>
      <p>
        Each one has the mods, settings and worlds. Your own backups stay. Of the automatic ones,
        the last five are kept.
      </p>
      {backups.length > 0 && (
        <ul className="list update-list">
          {backups.map((b) => (
            <li key={b.id}>
              <div className="what">
                <strong>{b.reason}</strong>
                <span>
                  {when(b)} · {count(b.worlds.length, "world")}
                </span>
                {run?.backup.id === b.id && <span className="reason">{outcomes[run.state]}</span>}
              </div>
              <button
                aria-label={`Go back to ${when(b)}`}
                disabled={busy !== null}
                onClick={() => updates.setGoingBack(b)}
              >
                Go back
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
