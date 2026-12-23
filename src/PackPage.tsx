import { useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import { FindMods } from "./FindMods";
import { Art, Confirm, Icon } from "./ui";

/** Files in the pack that say they can't work without this one. */
function neededBy(pack: api.Pack, file: api.PackFile) {
  const needs = (d: api.Dependency) =>
    d.dependency_type === "required" &&
    ((d.project_id !== null && d.project_id === file.project_id) ||
      (d.version_id !== null && d.version_id === file.version_id));
  return pack.files.filter((f) => f.path !== file.path && f.dependencies.some(needs));
}

export function PackPage(props: {
  pack: api.Pack;
  onChange: (pack: api.Pack) => void;
  onBack: () => void;
  onDeleted: () => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack } = props;
  const [tab, setTab] = useState<"mods" | "find">(pack.files.length ? "mods" : "find");
  const [removing, setRemoving] = useState<api.PackFile | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [starting, setStarting] = useState(false);

  async function remove(file: api.PackFile) {
    setRemoving(null);
    try {
      props.onChange(await api.removeFile(pack.id, file.path));
      props.onNotice({ text: `${file.title} was moved to the Recycle Bin` });
    } catch (error) {
      props.onError(error);
    }
  }

  async function play() {
    setStarting(true);
    try {
      await api.play(pack.id);
      props.onNotice({
        text: `The Minecraft Launcher is opening. Pick ${pack.name} next to its Play button, then press Play.`,
        stay: true,
      });
    } catch (error) {
      props.onError(error);
    } finally {
      setStarting(false);
    }
  }

  async function exportPack() {
    setExporting(true);
    try {
      if (await api.exportPack(pack.id)) props.onNotice({ text: `${pack.name} was exported` });
    } catch (error) {
      props.onError(error);
    } finally {
      setExporting(false);
    }
  }

  async function deletePack() {
    setDeleting(false);
    try {
      await api.deletePack(pack.id);
      props.onDeleted();
    } catch (error) {
      props.onError(error);
    }
  }

  const dependents = removing ? neededBy(pack, removing).map((f) => f.title) : [];

  return (
    <>
      <button className="quiet back" onClick={props.onBack}>
        ← Your packs
      </button>
      <div className="pack-head">
        <Art id={pack.id} name={pack.name} size="small" />
        <div>
          <h1>{pack.name}</h1>
          <p>
            Minecraft {pack.minecraft} · {api.loaderNames[pack.loader]} {pack.loader_version}
          </p>
        </div>
        <div className="buttons">
          <button className="quiet" onClick={() => setDeleting(true)}>
            Delete
          </button>
          <button onClick={() => void exportPack()} disabled={exporting}>
            {exporting ? "Exporting…" : "Export"}
          </button>
          <button className="primary" disabled={starting} onClick={() => void play()}>
            {starting ? "Getting ready…" : "Play"}
          </button>
        </div>
      </div>

      <div className="tabs">
        <button aria-pressed={tab === "mods"} onClick={() => setTab("mods")}>
          In this pack ({pack.files.length})
        </button>
        <button aria-pressed={tab === "find"} onClick={() => setTab("find")}>
          Find mods
        </button>
      </div>

      {tab === "find" ? (
        <FindMods
          pack={pack}
          onChange={props.onChange}
          onNotice={props.onNotice}
          onError={props.onError}
        />
      ) : pack.files.length === 0 ? (
        <div className="empty">
          <h2>This pack is empty</h2>
          <button className="primary" onClick={() => setTab("find")}>
            Find mods
          </button>
        </div>
      ) : (
        <ul className="list">
          {pack.files.map((file) => (
            <li key={file.path}>
              <Icon url={file.icon_url} title={file.title} />
              <div className="what">
                <strong>{file.title}</strong>
                <span>
                  {file.version_number ?? file.path}
                  {file.automatic && " · added because another mod needs it"}
                </span>
              </div>
              <button aria-label={`Remove ${file.title}`} onClick={() => setRemoving(file)}>
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}

      {removing && (
        <Confirm
          title={`Remove ${removing.title}?`}
          text={
            dependents.length
              ? `${dependents.join(", ")} won't work without it.`
              : "No other mod in this pack says it needs it."
          }
          action="Remove"
          onConfirm={() => void remove(removing)}
          onClose={() => setRemoving(null)}
        />
      )}
      {deleting && (
        <Confirm
          title={`Delete ${pack.name}?`}
          text="The whole pack moves to the Recycle Bin, so you can still get it back."
          action="Delete pack"
          onConfirm={() => void deletePack()}
          onClose={() => setDeleting(false)}
        />
      )}
    </>
  );
}
