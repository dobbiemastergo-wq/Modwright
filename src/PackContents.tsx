import { type ReactNode, useEffect, useState } from "react";
import type { Notice } from "./App";
import type { Pack, PackFile } from "./api";
import "./content.css";
import * as content from "./contentApi";
import { Heart } from "./favourites/Heart";
import { Glyph } from "./icons";
import type { Viewing } from "./modPage/ModPage";
import { OpenPage } from "./modPage/OpenPage";
import { downloads, useJob } from "./downloads/downloads";
import { Dialog, Icon } from "./ui";

interface Props {
  pack: Pack;
  onChange: (pack: Pack) => void;
  /** Asks before it removes the file. */
  onRemove: (file: PackFile) => void;
  onOpen: (page: Viewing) => void;
  onFind: () => void;
  /** Buttons next to the search box. */
  tools: ReactNode;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

/** Everything in a pack, with a switch for each file. */
export function PackContents(props: Props) {
  const { pack } = props;
  const [busy, setBusy] = useState(false);
  const [text, setText] = useState("");
  const [asking, setAsking] = useState<{ file: PackFile; others: PackFile[] } | null>(null);

  async function work(job: () => Promise<void>) {
    setAsking(null);
    setBusy(true);
    try {
      await job();
    } catch (error) {
      props.onError(error);
    } finally {
      setBusy(false);
    }
  }

  const change = (files: PackFile[], on: boolean) =>
    work(async () => {
      const paths = files.map((f) => f.path);
      const result = await content.switchFiles(pack.id, paths, on);
      props.onChange(result.pack);
      if (result.also.length) {
        props.onNotice({
          text: `${result.also.join(" and ")} was switched on too, because it is needed.`,
        });
      }
    });

  function flip(file: PackFile) {
    const others = content.isOn(file) ? content.neededBy(pack, file) : [];
    if (others.length) setAsking({ file, others });
    else void change([file], !content.isOn(file));
  }

  if (pack.files.length === 0) {
    return pack.loader === "vanilla" ? (
      <div className="empty">
        <h2>This pack has no mod loader</h2>
        <p>It plays Minecraft without mods, with its own worlds and settings.</p>
        <div className="buttons">
          <button onClick={props.onFind}>Find resource packs</button>
          {props.tools}
        </div>
      </div>
    ) : (
      <div className="empty">
        <h2>This pack is empty</h2>
        <p>You can also drag mods from a folder on your PC onto this window.</p>
        <div className="buttons">
          <button className="primary" onClick={props.onFind}>
            Find mods
          </button>
          {props.tools}
        </div>
      </div>
    );
  }
  const shown = pack.files.filter((f) => content.matches(f, text));
  const groups = [...content.allKinds, null].map((kind) => ({
    kind,
    title: kind ? content.kinds[kind].title : "Other files",
    files: shown.filter((f) => content.kindOf(f) === kind),
  }));
  return (
    <div className="contents">
      <div className="search-row">
        <div className="search">
          <Glyph name="search" />
          <input
            type="search"
            aria-label="Search in this pack"
            placeholder="Search in this pack"
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
        </div>
        {props.tools}
      </div>
      {shown.length === 0 && <p className="none">Nothing in this pack matches “{text.trim()}”.</p>}
      {groups
        .filter((group) => group.files.length > 0)
        .map(({ kind, title, files }) => (
          <section className="content-group" key={title}>
            <h2>
              {title} <span>{files.length}</span>
            </h2>
            {kind === "shader" && <ShaderHelp {...props} />}
            <ul className="list">
              {files.map((file) => (
                <li key={file.path} className={content.isOn(file) ? undefined : "off"}>
                  <Icon url={file.icon_url} title={file.title} />
                  <div className="what">
                    <FileTitle file={file} onOpen={props.onOpen} />
                    <span>
                      {!content.isOn(file) && "Switched off · "}
                      {file.version_number ?? file.path}
                      {!file.project_id && " · not from Modrinth"}
                      {file.automatic && " · needed by something else"}
                      {file.pinned && " · won't be updated"}
                    </span>
                  </div>
                  {kind && file.project_id && (
                    <Heart
                      item={{ ...file, project_id: file.project_id, kind }}
                      onError={props.onError}
                    />
                  )}
                  <input
                    type="checkbox"
                    role="switch"
                    aria-label={`Use ${file.title}`}
                    checked={content.isOn(file)}
                    disabled={busy}
                    onChange={() => flip(file)}
                  />
                  <button
                    aria-label={`Remove ${file.title}`}
                    disabled={busy}
                    onClick={() => props.onRemove(file)}
                  >
                    Remove
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ))}
      {asking && (
        <Dialog title={`Switch ${asking.file.title} off?`} onClose={() => setAsking(null)}>
          <p>
            These don't work without it, so they are switched off too:{" "}
            {asking.others.map((f) => f.title).join(", ")}.
          </p>
          <div className="buttons">
            <button onClick={() => setAsking(null)}>Cancel</button>
            <button
              className="primary"
              onClick={() => void change([asking.file, ...asking.others], false)}
            >
              Switch {asking.others.length + 1} off
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}

/** Files that aren't on Modrinth have no page. */
function FileTitle({ file, onOpen }: { file: PackFile; onOpen: (page: Viewing) => void }) {
  const kind = content.kindOf(file);
  const { project_id: project, title, icon_url } = file;
  if (!kind || !project) return <strong>{title}</strong>;
  return <OpenPage title={title} onOpen={() => onOpen({ project, kind, title, icon_url })} />;
}

/** Offers the mod that shaders need, when the pack has shaders but not that mod. */
function ShaderHelp(props: Props) {
  const { pack } = props;
  const job = useJob("shader mod", pack.id);
  const [found, setFound] = useState<content.ShaderMod | null>(null);
  useEffect(() => {
    let current = true;
    // Without internet there is nothing to offer, and the list still works.
    content.shaderMod(pack.id).then(
      (result) => current && setFound(result),
      () => {},
    );
    return () => {
      current = false;
    };
  }, [pack]);

  if (found?.state === "missing") {
    return (
      <p className="shader-help">
        These need a mod such as {found.title} to work.
        <button
          className="primary"
          disabled={job !== null}
          onClick={() =>
            downloads.run({
              label: `Adding ${found.title}`,
              pack,
              key: "shader mod",
              work: (onStep) =>
                content.addContent(pack.id, "mod", found.project, null, false, onStep),
              done: (added) => {
                props.onChange(added.pack);
                props.onNotice({ text: `Added ${found.title}` });
              },
            })
          }
        >
          {job ? "Adding…" : `Add ${found.title}`}
        </button>
      </p>
    );
  }
  if (found?.state === "unavailable") {
    return (
      <p className="shader-help">
        These won't work, because Modrinth has no shader mod for this Minecraft version and loader.
      </p>
    );
  }
  // When it is only switched off, its own switch is right above.
  return null;
}
