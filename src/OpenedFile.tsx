import { useEffect, useState } from "react";
import { loaderNames, type Pack, type Step } from "./api";
import { importOpened, type Preview, previewOpened } from "./desktopApi";
import "./share.css";
import { Dialog, Progress } from "./ui";

function describe({ loader, minecraft, mods, size }: Preview) {
  const megabytes = Math.round(size / 1_000_000);
  return [
    `${loaderNames[loader]} ${minecraft}`,
    mods.length === 1 ? "1 mod" : `${mods.length} mods`,
    megabytes < 1 ? "less than 1 MB to download" : `${megabytes} MB to download`,
  ].join(" · ");
}

/** Shows what is in a pack file that the player opened, before it is imported. */
export function OpenedFile(props: {
  path: string;
  onClose: () => void;
  onAdded: (pack: Pack, note: string | null) => void;
}) {
  const { path } = props;
  const [found, setFound] = useState<Preview | null>(null);
  const [error, setError] = useState("");
  const [adding, setAdding] = useState<{ step: Step | null } | null>(null);

  useEffect(() => {
    previewOpened(path).then(setFound, (e) => setError(String(e)));
  }, [path]);

  async function add() {
    setAdding({ step: null });
    setError("");
    try {
      const { pack, note } = await importOpened(path, (step) => setAdding({ step }));
      props.onAdded(pack, note);
    } catch (e) {
      setError(String(e));
      setAdding(null);
    }
  }

  return (
    <Dialog title="Import this pack?" onClose={() => adding || props.onClose()}>
      <div className="share">
        <p>{path.split(/[\\/]/).at(-1)}</p>
        {!found && !error && <Progress label="Looking inside" step={null} />}
        {found && (
          <>
            <div>
              <h3>
                {found.name} {found.version}
              </h3>
              <p>{describe(found)}</p>
            </div>
            {found.mods.length > 0 && (
              <ul className="names">
                {found.mods.map((name) => (
                  <li key={name}>{name}</li>
                ))}
              </ul>
            )}
          </>
        )}
        {adding && <Progress label="Importing the pack" step={adding.step} />}
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="buttons">
        <button onClick={props.onClose} disabled={adding !== null}>
          {found ? "Cancel" : "Close"}
        </button>
        {found && (
          <button className="primary" disabled={adding !== null} onClick={() => void add()}>
            {adding ? "Importing…" : "Import pack"}
          </button>
        )}
      </div>
    </Dialog>
  );
}
