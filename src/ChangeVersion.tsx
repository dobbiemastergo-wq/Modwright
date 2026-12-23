import { type FormEvent, useEffect, useState } from "react";
import type { Notice } from "./App";
import { type Loader, loaderNames, minecraftVersions, type Pack, type Step } from "./api";
import { loaderChoices } from "./CreatePack";
import * as api from "./moveApi";
import { Dialog, Icon, Progress, Status } from "./ui";
import "./changeVersion.css";

const mods = (n: number) => (n === 1 ? "1 mod" : `${n} mods`);
const name = (target: api.Target) => `${loaderNames[target.loader]} ${target.minecraft}`;

interface Props {
  pack: Pack;
  onChange: (pack: Pack) => void;
  onAdded: (pack: Pack, text: string) => void;
  onNotice: (notice: Notice) => void;
}

/** The button beside a pack's version, and everything it opens. */
export function ChangeVersion(props: Props) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button className="change-version" onClick={() => setOpen(true)}>
        Change version
      </button>
      {open && <ChangeDialog {...props} onClose={() => setOpen(false)} />}
    </>
  );
}

function ChangeDialog(props: Props & { onClose: () => void }) {
  const { pack, onClose } = props;
  const [versions, setVersions] = useState<string[]>([pack.minecraft]);
  const [minecraft, setMinecraft] = useState(pack.minecraft);
  const [loader, setLoader] = useState<Loader>(pack.loader);
  const [report, setReport] = useState<api.MoveReport | null>(null);
  const [busy, setBusy] = useState<{ label: string; step: Step | null } | null>(null);
  /** A copy or change can't be stopped halfway, so the window stays open. */
  const [changing, setChanging] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    minecraftVersions().then(
      (all) => setVersions(all.includes(pack.minecraft) ? all : [pack.minecraft, ...all]),
      (e) => setError(String(e)),
    );
  }, [pack.minecraft]);

  async function work(label: string, job: (onStep: (step: Step) => void) => Promise<void>) {
    setBusy({ label, step: null });
    setError("");
    try {
      await job((step) => setBusy({ label, step }));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
      setChanging(false);
    }
  }

  function check(event: FormEvent) {
    event.preventDefault();
    void work("Checking the mods", async (onStep) => {
      setReport(await api.checkMove(pack.id, { minecraft, loader }, onStep));
    });
  }

  function change(target: api.Target) {
    setChanging(true);
    void work("Backing up and changing the pack", async () => {
      const moved = await api.movePack(pack.id, target);
      props.onChange(moved.pack);
      props.onNotice({
        text: `${pack.name} is now on ${name(target)}. You can undo it under Updates.`,
        stay: true,
      });
      onClose();
    });
  }

  function copy(target: api.Target, title: string, worlds: boolean) {
    setChanging(true);
    void work("Making the copy", async (onStep) => {
      const made = await api.moveCopy(pack.id, target, title, worlds, onStep);
      onClose();
      props.onAdded(made, `${made.name} was made. ${pack.name} is still the same.`);
    });
  }

  const same = minecraft === pack.minecraft && loader === pack.loader;
  return (
    <Dialog
      title={report ? `${pack.name} on ${name(report)}` : "Change version"}
      onClose={() => changing || onClose()}
    >
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {busy ? (
        <>
          <Progress label={busy.label} step={busy.step} />
          {!changing && (
            <div className="buttons">
              <button onClick={onClose}>Cancel</button>
            </div>
          )}
        </>
      ) : report ? (
        <Report
          pack={pack}
          report={report}
          onBack={() => setReport(null)}
          onChange={change}
          onCopy={copy}
        />
      ) : (
        <form onSubmit={check}>
          <label>
            Minecraft version
            <select value={minecraft} onChange={(e) => setMinecraft(e.target.value)} autoFocus>
              {versions.map((v) => (
                <option key={v}>{v}</option>
              ))}
            </select>
          </label>
          <fieldset>
            <legend>Mod loader</legend>
            <div className="choices">
              {loaderChoices.map((c) => (
                <label key={c.loader} className="choice">
                  <input
                    type="radio"
                    name="loader"
                    checked={loader === c.loader}
                    onChange={() => setLoader(c.loader)}
                  />
                  <strong>{loaderNames[c.loader]}</strong>
                  <span>{c.hint}</span>
                </label>
              ))}
            </div>
          </fieldset>
          <p>You first see which mods work on it. Nothing changes yet.</p>
          <div className="buttons">
            <button type="button" onClick={onClose}>
              Cancel
            </button>
            <button className="primary" disabled={same}>
              Check mods
            </button>
          </div>
        </form>
      )}
    </Dialog>
  );
}

function Report(props: {
  pack: Pack;
  report: api.MoveReport;
  onBack: () => void;
  onChange: (target: api.Target) => void;
  onCopy: (target: api.Target, name: string, worlds: boolean) => void;
}) {
  const { pack, report } = props;
  const hasWorlds = report.worlds.length > 0;
  const [title, setTitle] = useState(`${pack.name} ${report.minecraft}`.slice(0, 80));
  const [worlds, setWorlds] = useState(hasWorlds && !report.older);
  const [step, setStep] = useState<"look" | "copy" | "change">("look");

  const of = (fate: api.MovedMod["fate"]) => report.mods.filter((m) => m.fate === fate);
  const [out, look, works] = [of("left_out"), of("needs_a_look"), of("works")];
  const total = out.length + look.length + works.length;
  const staying = total - out.length;
  // Not every world has something of these mods in it, but Modwright can't tell.
  const lost =
    hasWorlds && out.length > 0
      ? "Blocks and items from mods that are left out disappear from worlds."
      : "";
  const older = report.older && hasWorlds;

  if (step === "copy") {
    return (
      <form
        onSubmit={(e) => {
          e.preventDefault();
          props.onCopy(report, title, worlds);
        }}
      >
        <label>
          Name of the copy
          <input value={title} onChange={(e) => setTitle(e.target.value)} maxLength={80} autoFocus />
        </label>
        {hasWorlds && (
          <label className="with-worlds">
            <input type="checkbox" checked={worlds} onChange={(e) => setWorlds(e.target.checked)} />
            <span>Copy the worlds too</span>
          </label>
        )}
        {worlds && older && (
          <p className="world-warning">
            Minecraft {report.minecraft} is older, so the copied worlds can break or not open.
          </p>
        )}
        {worlds && lost && <p>{lost}</p>}
        <p>{pack.name} and its worlds stay as they are.</p>
        <div className="buttons">
          <button type="button" onClick={() => setStep("look")}>
            Back
          </button>
          <button className="primary" disabled={!title.trim()}>
            Make the copy
          </button>
        </div>
      </form>
    );
  }

  if (step === "change") {
    return (
      <>
        {older && (
          <p className="world-warning">
            Minecraft {report.minecraft} is older than {pack.minecraft}. Your worlds can break or not
            open in it. Making a copy is safer.
          </p>
        )}
        {lost && <p>{lost}</p>}
        <p>
          Modwright backs up the pack{hasWorlds && " and its worlds"} first, so you can go back.
        </p>
        <div className="buttons">
          <button onClick={() => setStep("look")}>Back</button>
          <button className={older ? "danger" : "primary"} onClick={() => props.onChange(report)}>
            Change {pack.name}
          </button>
        </div>
      </>
    );
  }

  return (
    <>
      <p className="verdict">
        {total === 0
          ? "This pack has no mods to check."
          : out.length === 0
            ? `${total === 1 ? "The mod comes" : `All ${total} mods come`} along.`
            : `${staying} of ${mods(total)} ${staying === 1 ? "comes" : "come"} along.`}
        {report.also_adds.length > 0 && ` They also need ${report.also_adds.join(", ")}.`}
      </p>
      {older && (
        <p className="world-warning">
          Minecraft {report.minecraft} is older than {pack.minecraft}. Worlds can break when they
          move to an older version.
        </p>
      )}
      <div className="fates">
        <Mods mods={out} />
        <Mods mods={look} />
        {works.length > 0 && (
          <details open={out.length + look.length === 0}>
            <summary>{mods(works.length)} without problems</summary>
            <Mods mods={works} />
          </details>
        )}
      </div>
      <div className="buttons">
        <button className="quiet" onClick={props.onBack}>
          Back
        </button>
        <button onClick={() => setStep("change")}>Change this pack</button>
        <button className="primary" onClick={() => setStep("copy")}>
          Make a copy
        </button>
      </div>
    </>
  );
}

const verdicts = {
  works: { kind: "safe", text: "Works" },
  needs_a_look: { kind: "careful", text: "Needs a look" },
  left_out: { kind: "bad", text: "Left out" },
  not_needed: { kind: "safe", text: "Not needed" },
} as const;

function Mods({ mods }: { mods: api.MovedMod[] }) {
  if (mods.length === 0) return null;
  return (
    <ul>
      {mods.map((m, i) => (
        <li key={i}>
          <Icon url={m.icon_url} title={m.title} />
          <div className="what">
            <strong>{m.title}</strong>
            {m.to !== null && (
              <span>{m.from === m.to ? "Same file" : m.from ? `${m.from} to ${m.to}` : m.to}</span>
            )}
            {m.reasons.map((reason) => (
              <span className="reason" key={reason}>
                {reason}
              </span>
            ))}
          </div>
          <Status {...verdicts[m.fate]} />
        </li>
      ))}
    </ul>
  );
}
