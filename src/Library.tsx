import type { Notice } from "./App";
import { loaderNames, type Pack, type Step } from "./api";
import { kindOf } from "./contentApi";
import { Cover } from "./Cover";
import { Landscape } from "./covers/Landscape";
import { looks } from "./covers/looks";
import { Glyph } from "./icons";
import { lastPack } from "./lastPack";
import { PlayButton } from "./PlayButton";
import { JumpBackIn } from "./servers/Servers";
import { Progress } from "./ui";

function describe(pack: Pack) {
  const count = pack.files.filter((f) => kindOf(f) === "mod").length;
  const mods = count === 1 ? "1 mod" : `${count} mods`;
  return `${loaderNames[pack.loader]} ${pack.minecraft}, ${mods}`;
}

export function Library(props: {
  packs: Pack[];
  importing: { step: Step | null } | null;
  onOpen: (id: string) => void;
  onCreate: () => void;
  onImport: () => void;
  onFind: () => void;
  onUseCode: () => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { packs } = props;
  const recent = lastPack();
  const featured = packs.find((pack) => pack.id === recent) ?? packs[0];
  const others = packs.filter((pack) => pack !== featured);

  const buttons = (
    <div className="buttons">
      <button onClick={props.onImport} disabled={props.importing !== null}>
        <Glyph name="import" />
        Import a pack
      </button>
      <button onClick={props.onUseCode}>
        <Glyph name="share" />
        Use a code
      </button>
      <button onClick={props.onCreate}>
        <Glyph name="plus" />
        New pack
      </button>
      <button className={featured ? "" : "primary"} onClick={props.onFind}>
        <Glyph name="search" />
        Find packs
      </button>
    </div>
  );
  const progress = props.importing && (
    <Progress label="Importing the pack" step={props.importing.step} />
  );

  if (!featured) {
    return (
      <>
        {progress}
        <section className="feature">
          <Landscape look={looks[0]} seed="first pack" />
          <div className="feature-body">
            <div>
              <h1>No packs yet</h1>
              <p>Find one on Modrinth, bring yours over from the Modrinth App, or start a new one.</p>
            </div>
            {buttons}
          </div>
        </section>
      </>
    );
  }

  return (
    <>
      <section className="feature">
        <Cover id={featured.id} />
        <div className="feature-body">
          <div>
            <h1>{featured.name}</h1>
            <p>{describe(featured)}</p>
          </div>
          <div className="buttons">
            <button className="big" onClick={() => props.onOpen(featured.id)}>
              Open pack
            </button>
            <PlayButton pack={featured} onNotice={props.onNotice} onError={props.onError} />
          </div>
        </div>
      </section>
      <JumpBackIn packs={packs} onNotice={props.onNotice} onError={props.onError} />
      <div className="heading">
        <h2>{others.length ? "Your other packs" : "Add another pack"}</h2>
        {buttons}
      </div>
      {progress}
      <div className="grid">
        {others.map((pack) => (
          <button key={pack.id} className="card" onClick={() => props.onOpen(pack.id)}>
            <Cover id={pack.id} />
            <strong>{pack.name}</strong>
            <span>{describe(pack)}</span>
          </button>
        ))}
      </div>
    </>
  );
}
