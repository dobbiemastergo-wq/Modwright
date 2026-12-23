import { useState } from "react";
import type { Notice } from "./App";
import type { Pack } from "./api";
import { Glyph } from "./icons";
import { exportPack, type Format } from "./packFilesApi";
import { ServerReady } from "./ServerReady";
import { makeServer, type ServerPack } from "./serverPackApi";
import { Dialog } from "./ui";
import "./packFiles.css";

const choices: { format: Format; name: string; hint: string }[] = [
  { format: "modrinth", name: "Modrinth pack", hint: "Best for sharing. It keeps all mods and settings." },
  {
    format: "curseforge",
    name: "CurseForge pack",
    hint: "Leaves out mods whose licence doesn't let others share them.",
  },
];

const shorten = (names: string[]) =>
  names.length > 6
    ? `${names.slice(0, 5).join(", ")} and ${names.length - 5} more`
    : names.join(", ");

export function ExportPack(props: {
  pack: Pack;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack } = props;
  const [choosing, setChoosing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [server, setServer] = useState<ServerPack | null>(null);

  async function save(format: Format) {
    setChoosing(false);
    setBusy(true);
    try {
      const leftOut = await exportPack(pack.id, format);
      if (leftOut?.length) {
        props.onNotice({
          text: `${pack.name} was exported without ${shorten(leftOut)}. Friends who use Modwright still get the ones that are on Modrinth.`,
          stay: true,
        });
      } else if (leftOut) {
        props.onNotice({ text: `${pack.name} was exported` });
      }
    } catch (error) {
      props.onError(error);
    } finally {
      setBusy(false);
    }
  }

  async function saveServer() {
    setChoosing(false);
    setBusy(true);
    try {
      setServer(await makeServer(pack.id));
    } catch (error) {
      props.onError(error);
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <button className="big" onClick={() => setChoosing(true)} disabled={busy}>
        <Glyph name="export" />
        {busy ? "Exporting…" : "Export"}
      </button>
      {choosing && (
        <Dialog title={`Export ${pack.name}`} onClose={() => setChoosing(false)}>
          <div className="formats">
            {choices.map((c) => (
              <button key={c.format} aria-label={c.name} onClick={() => void save(c.format)}>
                <strong>{c.name}</strong>
                <span>{c.hint}</span>
              </button>
            ))}
            <button aria-label="Server" onClick={() => void saveServer()}>
              <strong>Server</strong>
              <span>Runs a Minecraft server for this pack, so you can play together.</span>
            </button>
          </div>
          <div className="buttons">
            <button onClick={() => setChoosing(false)}>Cancel</button>
          </div>
        </Dialog>
      )}
      {server && (
        <ServerReady
          name={pack.name}
          server={server}
          onClose={() => setServer(null)}
          onError={props.onError}
        />
      )}
    </>
  );
}
