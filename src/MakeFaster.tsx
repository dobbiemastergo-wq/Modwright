import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import type { Notice } from "./App";
import { loaderNames, type Pack, type Step } from "./api";
import "./faster.css";
import { addFasterMods, type Faster, fasterMods } from "./fasterApi";
import { Glyph } from "./icons";
import { Dialog, Icon, Progress } from "./ui";

interface Props {
  pack: Pack;
  onChange: (pack: Pack) => void;
  /** Called after a backup was made. */
  onBackup: () => void;
  onNotice: (notice: Notice) => void;
}

export function MakeFaster(props: Props) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button className="make-faster" onClick={() => setOpen(true)}>
        <Glyph name="bolt" />
        Make it faster
      </button>
      {/* Not inside the row of tabs, which has its own look for buttons. */}
      {open &&
        createPortal(<FasterMods {...props} onClose={() => setOpen(false)} />, document.body)}
    </>
  );
}

function FasterMods({ pack, onChange, onBackup, onNotice, onClose }: Props & { onClose: () => void }) {
  const [found, setFound] = useState<Faster | null>(null);
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const [step, setStep] = useState<Step | null>(null);
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    fasterMods(pack.id, (s) => current && setStep(s)).then(
      (result) => {
        if (!current) return;
        setFound(result);
        setChosen(new Set(result.suggestions.map((s) => s.key)));
      },
      (e) => current && setError(String(e)),
    );
    return () => {
      current = false;
    };
  }, [pack.id]);

  function toggle(key: string) {
    const next = new Set(chosen);
    if (!next.delete(key)) next.add(key);
    setChosen(next);
  }

  async function add() {
    setAdding(true);
    setError("");
    try {
      const { pack: faster } = await addFasterMods(pack.id, [...chosen]);
      onChange(faster);
      onBackup();
      onNotice({
        text: `Added ${chosen.size === 1 ? "1 mod" : `${chosen.size} mods`}. You can undo it under Updates.`,
      });
      onClose();
    } catch (e) {
      setError(String(e));
      setAdding(false);
    }
  }

  const some = found !== null && found.suggestions.length > 0;
  return (
    <Dialog title="Make it faster" onClose={() => !adding && onClose()}>
      <div className="faster">
        {!found && !error && <Progress label="Finding mods that fit" step={step} />}
        {some && (
          <ul className="list">
            {found.suggestions.map((s) => (
              <li key={s.key}>
                <label>
                  <input
                    type="checkbox"
                    aria-label={s.title}
                    checked={chosen.has(s.key)}
                    disabled={adding}
                    onChange={() => toggle(s.key)}
                  />
                  <Icon url={s.icon_url} title={s.title} />
                  <span className="what">
                    <strong>{s.title}</strong>
                    <span className="description">{s.about}</span>
                    {s.also_adds.length > 0 && <span>Also adds {s.also_adds.join(", ")}</span>}
                  </span>
                </label>
              </li>
            ))}
          </ul>
        )}
        {found && !some && (
          <p>
            {found.have.length > 0
              ? "There is nothing more to add."
              : `No mods found for ${loaderNames[pack.loader]} ${pack.minecraft}.`}
          </p>
        )}
        {found && found.have.length > 0 && (
          <p className="have">
            <Glyph name="check" />
            In your pack: {found.have.join(", ")}
          </p>
        )}
        {found && found.left_out.length > 0 && (
          <details>
            <summary>Left out, because they clash ({found.left_out.length})</summary>
            <ul className="plain">
              {found.left_out.map((m) => (
                <li key={m.title}>
                  {m.title}: {m.reason}
                </li>
              ))}
            </ul>
          </details>
        )}
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
      </div>
      <div className="buttons">
        <button disabled={adding} onClick={onClose}>
          {some ? "Cancel" : "Close"}
        </button>
        {some && (
          <button
            className="primary"
            disabled={adding || chosen.size === 0}
            onClick={() => void add()}
          >
            {adding ? "Adding…" : `Add ${chosen.size} selected`}
          </button>
        )}
      </div>
    </Dialog>
  );
}
