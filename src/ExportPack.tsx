import { useEffect, useState } from "react";
import type { Notice } from "./App";
import type { Pack } from "./api";
import { Glyph } from "./icons";
import { ServerReady } from "./ServerReady";
import { makeServer, type ServerPack } from "./serverPackApi";
import { exportExtras, exportPack, type Extra, type Format } from "./packFilesApi";
import { Dialog } from "./ui";
import "./packFiles.css";

const choices: { format: Format; name: string; hint: string }[] = [
  { format: "modrinth", name: "Modrinth pack", hint: "Best for sharing. It keeps all mods." },
  {
    format: "curseforge",
    name: "CurseForge pack",
    hint: "Leaves out mods whose licence doesn't let others share them.",
  },
];

const known: Record<string, string> = {
  "options.txt": "Game settings and keys",
  "optionsof.txt": "OptiFine settings",
  "optionsshaders.txt": "OptiFine shader settings",
  saves: "Your worlds",
  screenshots: "Your screenshots",
  "servers.dat": "Your server list",
};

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
  const [extras, setExtras] = useState<Extra[] | null>(null);
  const { onError } = props;

  useEffect(() => {
    if (!choosing) return;
    let current = true;
    setExtras(null);
    exportExtras(pack.id).then(
      (found) => current && setExtras(found),
      (error) => current && onError(error),
    );
    return () => {
      current = false;
    };
  }, [choosing, pack.id, onError]);

  const flip = (name: string) =>
    setExtras(
      (all) =>
        all && all.map((e) => (e.name === name ? { ...e, included: !e.included } : e)),
    );

  async function save(format: Format) {
    setChoosing(false);
    setBusy(true);
    try {
      const leftOut = await exportPack(
        pack.id,
        format,
        extras && extras.filter((e) => e.included).map((e) => e.name),
      );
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
          {extras && extras.length > 0 && (
            <fieldset className="extras">
              <legend>What else goes in, besides mods and their settings</legend>
              <div>
                {extras.map((e) => (
                  <label key={e.name}>
                    <input type="checkbox" checked={e.included} onChange={() => flip(e.name)} />
                    {known[e.name.toLowerCase()] ?? e.name}
                  </label>
                ))}
              </div>
              <p>Anything you leave unticked stays out. So do logs and temporary files.</p>
            </fieldset>
          )}
          <div className="formats">
            {choices.map((c) => (
              <button key={c.format} aria-label={c.name} onClick={() => void save(c.format)}>
                <strong>{c.name}</strong>
                <span>{c.hint}</span>
              </button>
            ))}
            {pack.loader !== "vanilla" && (
              <button aria-label="Server" onClick={() => void saveServer()}>
                <strong>Server</strong>
                <span>Runs a Minecraft server for this pack, so you can play together.</span>
              </button>
            )}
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
