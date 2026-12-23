import { useId, useState } from "react";
import type { Pack, Step } from "../api";
import { Glyph } from "../icons";
import { Dialog, Progress } from "../ui";
import * as api from "./api";

interface Props {
  pack: Pack;
  info: api.PackInfo | undefined;
  /** Every group there is. */
  groups: string[];
  onCopied: (pack: Pack) => void;
  onGrouped: () => void;
}

/** What can be done with a pack without opening it. */
export function PackMenu(props: Props) {
  const { pack } = props;
  const menu = useId();
  const [task, setTask] = useState<"copy" | "group" | null>(null);
  const close = () => setTask(null);
  const choice = (next: "copy" | "group") => ({
    popoverTarget: menu,
    popoverTargetAction: "hide" as const,
    onClick: () => setTask(next),
  });
  return (
    <>
      <button className="pack-more" aria-label={`More for ${pack.name}`} popoverTarget={menu}>
        <Glyph name="more" />
      </button>
      <div className="pack-menu" id={menu} popover="auto">
        <button {...choice("copy")}>
          <Glyph name="copy" />
          Make a copy
        </button>
        <button {...choice("group")}>
          <Glyph name="folder" />
          Move to a group
        </button>
      </div>
      {task === "copy" && <CopyPack {...props} onClose={close} />}
      {task === "group" && <ChooseGroup {...props} onClose={close} />}
    </>
  );
}

function CopyPack({ pack, info, onCopied, onClose }: Props & { onClose: () => void }) {
  const [name, setName] = useState(`${pack.name} copy`);
  const [worlds, setWorlds] = useState(false);
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState<Step | null>(null);
  const [error, setError] = useState("");
  const count = info?.worlds ?? 0;

  async function copy() {
    setBusy(true);
    setError("");
    try {
      const made = await api.copyPack(pack.id, name, worlds, setStep);
      onClose();
      onCopied(made);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  return (
    <Dialog title={`Copy ${pack.name}`} onClose={() => !busy && onClose()}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void copy();
        }}
      >
        <label>
          Name of the copy
          <input
            value={name}
            maxLength={80}
            disabled={busy}
            onChange={(e) => setName(e.target.value)}
            autoFocus
          />
        </label>
        {count > 0 && (
          <label className="copy-worlds">
            <input
              type="checkbox"
              checked={worlds}
              disabled={busy}
              onChange={(e) => setWorlds(e.target.checked)}
            />
            Also copy {count === 1 ? "its world" : `its ${count} worlds`}
          </label>
        )}
        {busy && <Progress label="Copying" step={step} />}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="buttons">
          <button type="button" disabled={busy} onClick={onClose}>
            Cancel
          </button>
          <button className="primary" disabled={busy || !name.trim()}>
            {busy ? "Copying…" : "Make the copy"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

function ChooseGroup({ pack, info, groups, onGrouped, onClose }: Props & { onClose: () => void }) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const now = info?.group ?? null;

  async function move(group: string | null) {
    try {
      await api.setGroup(pack.id, group);
      onClose();
      onGrouped();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <Dialog title={`Move ${pack.name} to a group`} onClose={onClose}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void move(name);
        }}
      >
        {groups.length > 0 && (
          <div className="chips" role="group" aria-label="Groups">
            {groups.map((group) => (
              <button
                key={group}
                type="button"
                aria-pressed={group === now}
                onClick={() => void move(group)}
              >
                {group}
              </button>
            ))}
            {now && (
              <button type="button" onClick={() => void move(null)}>
                No group
              </button>
            )}
          </div>
        )}
        <label>
          New group
          <input
            value={name}
            maxLength={40}
            placeholder="With friends"
            onChange={(e) => setName(e.target.value)}
            autoFocus
          />
        </label>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="buttons">
          <button type="button" onClick={onClose}>
            Cancel
          </button>
          <button className="primary" disabled={!name.trim()}>
            Make the group
          </button>
        </div>
      </form>
    </Dialog>
  );
}
