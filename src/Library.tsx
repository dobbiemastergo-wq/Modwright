import { loaderNames, type Pack, type Step } from "./api";
import { Art, Progress } from "./ui";

export function Library(props: {
  packs: Pack[];
  importing: { step: Step | null } | null;
  onOpen: (id: string) => void;
  onCreate: () => void;
  onImport: () => void;
}) {
  const buttons = (
    <div className="buttons">
      <button onClick={props.onImport} disabled={props.importing !== null}>
        Import a pack
      </button>
      <button className="primary" onClick={props.onCreate}>
        New pack
      </button>
    </div>
  );

  return (
    <>
      <div className="heading">
        <h1>Your packs</h1>
        {props.packs.length > 0 && buttons}
      </div>
      {props.importing && <Progress label="Importing the pack" step={props.importing.step} />}
      {props.packs.length === 0 ? (
        <div className="empty">
          <h2>No packs yet</h2>
          <p>Start a new one, or import a .mrpack file from Modrinth or a friend.</p>
          {buttons}
        </div>
      ) : (
        <div className="grid">
          {props.packs.map((pack) => (
            <button key={pack.id} className="card" onClick={() => props.onOpen(pack.id)}>
              <Art id={pack.id} name={pack.name} size="large" />
              <strong>{pack.name}</strong>
              <span>
                {loaderNames[pack.loader]} {pack.minecraft}
              </span>
              <span>{pack.files.length === 1 ? "1 mod" : `${pack.files.length} mods`}</span>
            </button>
          ))}
        </div>
      )}
    </>
  );
}
