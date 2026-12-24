import "./share.css";
import { type ServerPack, showServer } from "./serverPackApi";
import { loaderNames, type Pack } from "./api";
import { Dialog } from "./ui";

function Names({ title, names }: { title: string; names: string[] }) {
  if (names.length === 0) return null;
  return (
    <>
      <strong>{title}</strong>
      <ul className="names">
        {names.map((name, i) => (
          <li key={i}>{name}</li>
        ))}
      </ul>
    </>
  );
}

/** What to do with a server that was just made, and what isn't in it. */
export function ServerReady(props: {
  pack: Pack;
  /** Whether it can be started on this PC. */
  host: boolean;
  server: ServerPack;
  onClose: () => void;
  onError: (error: unknown) => void;
}) {
  const { pack, server } = props;
  const loader = pack.loader === "vanilla" ? "" : ` with ${loaderNames[pack.loader]} ${pack.loader_version}`;

  function show() {
    props.onClose();
    showServer().catch(props.onError);
  }

  return (
    <Dialog title={`The server for ${pack.name} is ready`} onClose={props.onClose}>
      <div className="share">
        <p>
          {props.host
            ? "Unzip it and open start.bat. The first time, it asks if you agree with Minecraft's EULA and downloads the server."
            : `Unzip it into the folder of a Minecraft ${pack.minecraft} server${loader}.`}
        </p>
        <Names title="Left out, because only players need them:" names={server.left_out} />
        <Names title="May not work on a server:" names={server.unsure} />
        <Names title="Not in it, because this pack still misses them:" names={server.missing} />
      </div>
      <div className="buttons">
        <button onClick={props.onClose}>Close</button>
        <button className="primary" onClick={show}>
          Show in folder
        </button>
      </div>
    </Dialog>
  );
}
