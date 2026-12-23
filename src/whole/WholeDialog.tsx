import { useEffect, useRef, useState } from "react";
import type { Notice } from "../App";
import { loaderNames, type Pack, type Step } from "../api";
import "../share.css";
import { Dialog, Icon, Progress } from "../ui";
import * as api from "./api";

export type Task = { kind: "modrinth"; version: string } | { kind: "friend" } | { kind: "compare" };

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Checks first, shows what would happen, and only then changes the pack. */
export function WholeDialog(props: {
  pack: Pack;
  task: Task;
  onClose: () => void;
  onDone: (pack: Pack, notice: Notice) => void;
}) {
  const { pack, task } = props;
  const comparing = task.kind === "compare";
  const [code, setCode] = useState("");
  const [report, setReport] = useState<api.Report | null>(null);
  const [busy, setBusy] = useState<{ label: string; step: Step | null } | null>(null);
  const [error, setError] = useState("");
  const [keepExtra, setKeepExtra] = useState(false);
  const [packSettings, setPackSettings] = useState(false);

  async function work(label: string, job: (onStep: (step: Step) => void) => Promise<void>) {
    setBusy({ label, step: null });
    setError("");
    try {
      await job((step) => setBusy({ label, step }));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  const check = (from: api.From) =>
    work(comparing ? "Comparing the mods" : "Checking the new version", async (onStep) => {
      setReport(
        comparing && from.kind === "code"
          ? await api.comparePack(pack.id, from.code, onStep)
          : await api.checkWhole(pack.id, from, onStep),
      );
    });

  const apply = () =>
    work("Backing up and changing the pack", async () => {
      const choices = { keep_extra: keepExtra, pack_settings: packSettings };
      const done = await api.applyWhole(pack.id, choices);
      const left = done.left_out.map((m) => m.title).join(", ");
      props.onDone(done.pack, {
        text: `${comparing ? "Your mods now match" : `${pack.name} was updated`}.${
          left && ` Left out: ${left}.`
        } You can undo it under Backups.`,
        stay: true,
      });
    });

  // A version from Modrinth needs nothing more from the player.
  const started = useRef(false);
  useEffect(() => {
    if (task.kind !== "modrinth" || started.current) return;
    started.current = true;
    void check(task);
  });

  const title = comparing
    ? "Compare with a friend"
    : task.kind === "friend"
      ? "Update from a friend"
      : `Update ${pack.name}`;
  const same =
    report !== null &&
    report.changes.length + report.left_out.length + report.settings + report.settings_kept === 0 &&
    report.from.minecraft === report.to.minecraft &&
    report.from.loader === report.to.loader &&
    report.from.loader_version === report.to.loader_version;
  // A new version can be the same on this PC, but then the pack should still know it has it.
  const done = same && (comparing || report.from.version === report.to.version);
  const onlyYours = report?.changes.some((c) => c.kind === "removed") ?? false;

  return (
    <Dialog title={title} onClose={() => busy || props.onClose()}>
      {busy ? (
        <Progress {...busy} />
      ) : report ? (
        <div className="whole-report">
          {done ? (
            <p>{comparing ? "You have the same mods." : "You already have all of this."}</p>
          ) : (
            <Details report={report} comparing={comparing} />
          )}
        </div>
      ) : (
        task.kind !== "modrinth" && (
          <div className="share">
            <p>
              {comparing
                ? "Your friend presses Share on their pack and sends you the code."
                : "Paste your friend's new code, or choose the .mrpack file they sent."}
            </p>
            <textarea
              aria-label="Code"
              placeholder="Paste the code from your friend here"
              rows={5}
              value={code}
              onChange={(e) => setCode(e.target.value)}
              spellCheck={false}
              autoFocus
            />
          </div>
        )
      )}
      {!busy && comparing && onlyYours && (
        <label className="whole-choice">
          <input
            type="checkbox"
            checked={keepExtra}
            onChange={(e) => setKeepExtra(e.target.checked)}
          />
          Keep the mods only you have
        </label>
      )}
      {!busy && report !== null && report.settings_kept > 0 && (
        <label className="whole-choice">
          <input
            type="checkbox"
            checked={packSettings}
            onChange={(e) => setPackSettings(e.target.checked)}
          />
          Replace {count(report.settings_kept, "settings file")} that changed on your PC with
          the pack's
        </label>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="buttons">
        <button onClick={props.onClose} disabled={busy !== null}>
          {done ? "Close" : "Cancel"}
        </button>
        {!report && task.kind === "friend" && (
          <button disabled={busy !== null} onClick={() => void check({ kind: "file" })}>
            Choose a file
          </button>
        )}
        {!report && task.kind !== "modrinth" && (
          <button
            className="primary"
            disabled={!code.trim() || busy !== null}
            onClick={() => void check({ kind: "code", code })}
          >
            {comparing ? "Compare" : "See what changes"}
          </button>
        )}
        {!report && task.kind === "modrinth" && error && (
          <button className="primary" onClick={() => void check(task)}>
            Try again
          </button>
        )}
        {report && !done && (
          <button className="primary" disabled={busy !== null} onClick={() => void apply()}>
            {comparing ? "Match my mods" : "Update pack"}
          </button>
        )}
      </div>
    </Dialog>
  );
}

function Details({ report, comparing }: { report: api.Report; comparing: boolean }) {
  const { from, to } = report;
  const of = (...kinds: api.Change["kind"][]) =>
    report.changes.filter((c) => kinds.includes(c.kind));
  const groups = [
    {
      title: comparing ? "Different version" : "Updated",
      changes: of("updated"),
    },
    { title: comparing ? "Only your friend has" : "New", changes: of("added") },
    { title: comparing ? "Only you have" : "Removed", changes: of("removed") },
    {
      title: "Switched on or off",
      changes: of("switchedon", "switchedoff"),
    },
  ].filter((g) => g.changes.length > 0);
  const text = (c: api.Change) => {
    if (c.kind === "switchedon") return "Will be switched on";
    if (c.kind === "switchedoff") return "Will be switched off";
    const [old, now] = [c.from ?? "another version", c.to ?? "another version"];
    if (c.kind === "updated") return comparing ? `You ${old} · friend ${now}` : `${old} to ${now}`;
    return (c.kind === "added" ? c.to : c.from) ?? "";
  };
  const loader = (b: api.Report["from"]) => `${loaderNames[b.loader]} ${b.loader_version}`;
  return (
    <>
      {from.minecraft !== to.minecraft && (
        <p className="whole-warning">
          Minecraft changes from {from.minecraft} to {to.minecraft}. Not every world survives that.
          Your worlds are backed up first.
        </p>
      )}
      {loader(from) !== loader(to) && (
        <p>
          {loader(from)} becomes {loader(to)}.
        </p>
      )}
      {groups.map((group) => (
        <section key={group.title}>
          <h3>
            {group.title} <span>{group.changes.length}</span>
          </h3>
          <ul>
            {group.changes.map((c, i) => (
              <li key={i}>
                <Icon url={c.icon_url} title={c.title} />
                <strong>{c.title}</strong>
                <span>{text(c)}</span>
              </li>
            ))}
          </ul>
        </section>
      ))}
      {report.left_out.length > 0 && (
        <section>
          <h3>
            {comparing ? "Doesn't work with these mods" : "Your mods that don't work with it"}{" "}
            <span>{report.left_out.length}</span>
          </h3>
          <ul>
            {report.left_out.map((m) => (
              <li key={m.title} className="reason">
                <strong>{m.title}</strong>
                <span>{m.reason}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
      {report.warnings.map((w) => (
        <p key={w}>{w}</p>
      ))}
      {report.settings > 0 && <p>{count(report.settings, "settings file")} will change.</p>}
      {!comparing && report.yours.length > 0 && (
        <p>Your own mods stay: {report.yours.join(", ")}.</p>
      )}
      {report.stays_out.length > 0 && (
        <p>You removed these before, so they stay out: {report.stays_out.join(", ")}.</p>
      )}
      {report.unknown.length > 0 && (
        <p>
          These aren't on Modrinth, so a code can't say if your friend has them:{" "}
          {report.unknown.join(", ")}.
        </p>
      )}
      {report.missing > 0 && (
        <p>{count(report.missing, "file")} in the code can no longer be found on Modrinth.</p>
      )}
    </>
  );
}
