import { memo, type ReactNode, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { Notice } from "./App";
import type { Pack, PackFile } from "./api";
import "./content.css";
import * as content from "./contentApi";
import * as api from "./contents/api";
import * as arranging from "./contents/arrange";
import { EditGroup } from "./contents/EditGroup";
import { Schematics } from "./contents/Schematics";
import { useContents } from "./contents/useContents";
import { downloads, useJob } from "./downloads/downloads";
import { Heart } from "./favourites/Heart";
import { size } from "./history/words";
import { Glyph } from "./icons";
import type { Viewing } from "./modPage/ModPage";
import { OpenPage } from "./modPage/OpenPage";
import { ago } from "./servers/ago";
import { Dialog, Icon } from "./ui";
import { useQueue } from "./useQueue";
import { useStable } from "./useStable";

const SORT = "contents-sort";
const FOLDED = "folded-groups";
/** The new order of the resource packs, between the names of files that were switched. */
const ORDER = "order";

function savedSort(): arranging.Sort {
  const saved = localStorage.getItem(SORT);
  return saved && saved in arranging.sorts ? (saved as arranging.Sort) : "name";
}

/** The groups that the player folded in all packs. */
function savedFolds(): string[] {
  try {
    return JSON.parse(localStorage.getItem(FOLDED) ?? "[]");
  } catch {
    return [];
  }
}

interface Props {
  pack: Pack;
  onChange: (pack: Pack) => void;
  /** Asks before it removes the file. */
  onRemove: (file: PackFile) => void;
  onOpen: (page: Viewing) => void;
  onFind: () => void;
  onFindBroken: () => void;
  /** Buttons next to the search box. */
  tools: ReactNode;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

/** Everything in a pack, with a switch for each file. */
export function PackContents(props: Props) {
  const { pack, onError, onNotice } = props;
  const { contents: saved, ready, refresh } = useContents(pack, onError);
  const menu = useId();
  /** Switches by the key of their file, and maybe the resource packs in a new order. */
  const [chosen, choose] = useQueue<boolean | string[]>(refresh, onError);
  const [text, setText] = useState("");
  const [filter, setFilter] = useState<arranging.Filter>("all");
  const [sort, setSort] = useState(savedSort);
  const [folded, setFolded] = useState(savedFolds);
  /** The group to change, or "new". */
  const [editing, setEditing] = useState<api.ModGroup | "new" | null>(null);
  const [asking, setAsking] = useState<{
    title: string;
    files: PackFile[];
    others: PackFile[];
  } | null>(null);
  const order = chosen.get(ORDER) as string[] | undefined;
  const contents = saved && order ? { ...saved, in_use: order } : saved;
  const isUsed = (file: PackFile) =>
    (chosen.get(content.keyOf(file.path)) as boolean | undefined) ??
    arranging.isUsed(file, contents);

  // The next change can start before the page shows what the last one did.
  const newest = useRef(pack);
  useLayoutEffect(() => {
    newest.current = pack;
  }, [pack]);

  function change(files: PackFile[], on: boolean) {
    setAsking(null);
    const keys = files.map((f) => content.keyOf(f.path));
    choose(
      keys.map((key) => [key, on]),
      async () => {
        const now = newest.current.files.filter((f) => keys.includes(content.keyOf(f.path)));
        const result = await content.switchFiles(pack.id, now.map((f) => f.path), on);
        newest.current = result.pack;
        props.onChange(result.pack);
        if (result.also.length) {
          const were = result.also.length > 1 ? "were" : "was";
          const are = result.also.length > 1 ? "they are" : "it is";
          onNotice({
            text: `${result.also.join(" and ")} ${were} switched on too, because ${are} needed.`,
          });
        }
      },
    );
  }

  /** Switches files off if any of them is on. `title` is what they are together. */
  function flip(files: PackFile[], title: string) {
    const on = files.filter(isUsed);
    const others = content.neededBy(pack, on, isUsed);
    if (others.length) setAsking({ title, files: on, others });
    else change(on.length ? on : files, on.length === 0);
  }

  function move(file: PackFile, by: -1 | 1) {
    if (!contents) return;
    const next = arranging.moved(contents.in_use, file.path, by);
    choose([[ORDER, next]], () => api.orderResourcePacks(pack.id, next));
  }

  // The same ones every time, so that a row is only drawn again when it changes itself.
  const onFlip = useStable((file: PackFile) => flip([file], file.title));
  const onMove = useStable(move);
  const onRemove = useStable(props.onRemove);
  const onOpen = useStable(props.onOpen);

  function fold(group: string) {
    const key = `${pack.id} ${group}`;
    const next = folded.includes(key) ? folded.filter((k) => k !== key) : [...folded, key];
    setFolded(next);
    localStorage.setItem(FOLDED, JSON.stringify(next));
  }

  async function copyList() {
    try {
      await navigator.clipboard.writeText(arranging.asText(pack, contents));
      onNotice({ text: `Copied the list of what is in ${pack.name}` });
    } catch {
      onNotice({ text: "The list couldn't be copied. Try again.", bad: true });
    }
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
  const searching = text.trim() !== "" || filter !== "all";
  const shown = arranging.arrange(pack.files, contents, { text, filter, sort });
  const of = (kind: content.Kind | null) => shown.filter((f) => content.kindOf(f) === kind);
  const mods = of("mod");
  const groups = (contents?.groups ?? []).map((group) => ({
    ...group,
    files: mods.filter((f) => group.paths.includes(f.path)),
    all: pack.files.filter((f) => group.paths.includes(f.path)),
  }));
  const loose = mods.filter((f) => !groups.some((g) => g.paths.includes(f.path)));
  const looks = arranging.byUse(of("resourcepack"), contents);
  // Where a pack goes isn't clear while some of them are hidden. The list looks the same
  // whichever of them are on, so that it doesn't jump with a switch.
  const inOrder = !searching && looks.length > 1;
  const plans =
    contents?.schematics?.filter((s) => {
      const name = s.name.toLowerCase();
      return filter === "all" && text.toLowerCase().split(/\s+/).every((w) => name.includes(w));
    }) ?? null;

  const row = (file: PackFile) => {
    const at = contents?.in_use.indexOf(file.path) ?? -1;
    const last = (contents?.in_use.length ?? 0) - 1;
    const key = content.keyOf(file.path);
    return (
      <FileRow
        key={key}
        file={file}
        used={isUsed(file)}
        switching={chosen.has(key)}
        sort={sort}
        added={contents?.added[file.path]}
        up={inOrder && at >= 0 && last > 0 ? at > 0 : null}
        down={at < last}
        onFlip={onFlip}
        onMove={onMove}
        onRemove={onRemove}
        onOpen={onOpen}
        onError={onError}
      />
    );
  };
  const section = (title: string, files: PackFile[], help?: ReactNode, ordered = false) =>
    files.length > 0 && (
      <section className="content-group">
        <h2>
          {title} <span>{files.length}</span>
        </h2>
        {help}
        <ul className={ordered ? "list ordered" : "list"}>{files.map(row)}</ul>
      </section>
    );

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
        <select
          aria-label="Show"
          value={filter}
          onChange={(e) => setFilter(e.target.value as arranging.Filter)}
        >
          {Object.entries(arranging.filters).map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
        <select
          aria-label="Sort by"
          value={sort}
          onChange={(e) => {
            setSort(e.target.value as arranging.Sort);
            localStorage.setItem(SORT, e.target.value);
          }}
        >
          {Object.entries(arranging.sorts).map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
        {props.tools}
        <button className="pack-more" aria-label="More for this list" popoverTarget={menu}>
          <Glyph name="more" />
        </button>
        <div className="pack-menu" id={menu} popover="auto">
          {pack.files.some((f) => content.kindOf(f) === "mod") && (
            <button
              popoverTarget={menu}
              popoverTargetAction="hide"
              onClick={() => setEditing("new")}
            >
              <Glyph name="folder" />
              Make a group of mods
            </button>
          )}
          {pack.files.some((f) => content.kindOf(f) === "mod" && isUsed(f)) && (
            <button popoverTarget={menu} popoverTargetAction="hide" onClick={props.onFindBroken}>
              <Glyph name="search" />
              Find the broken mod
            </button>
          )}
          <button
            popoverTarget={menu}
            popoverTargetAction="hide"
            onClick={() => void copyList()}
          >
            <Glyph name="copy" />
            Copy the list as text
          </button>
        </div>
      </div>
      {/* Groups and what is on would otherwise change right after it opens. */}
      {ready && (
        <>
          {shown.length === 0 && !plans?.length && (
            <p className="none">
              {text.trim()
                ? `Nothing in this pack matches “${text.trim()}”.`
                : "Nothing in this pack fits that filter."}
            </p>
          )}
          {mods.length > 0 && (
            <section className="content-group">
              <h2>
                Mods <span>{mods.length}</span>
              </h2>
              {groups
                .filter((group) => group.files.length > 0)
                .map((group) => {
                  const { name, all } = group;
                  const on = all.filter(isUsed).length;
                  // What was searched for shouldn't be hidden.
                  const open = searching || !folded.includes(`${pack.id} ${name}`);
                  return (
                    <section className="mod-group" key={name} aria-label={name}>
                      <div className="mod-group-top">
                        <button
                          className="fold"
                          aria-expanded={open}
                          disabled={searching}
                          onClick={() => fold(name)}
                        >
                          <Glyph name="unfold" />
                          {name}
                          <span>{on === all.length ? all.length : `${on} of ${all.length} on`}</span>
                        </button>
                        <button aria-label={`Change ${name}`} onClick={() => setEditing(group)}>
                          Change
                        </button>
                        <input
                          type="checkbox"
                          role="switch"
                          aria-label={`Use all of ${name}`}
                          checked={on > 0}
                          onChange={() => flip(all, name)}
                        />
                      </div>
                      {open && <ul className="list">{group.files.map(row)}</ul>}
                    </section>
                  );
                })}
              {loose.length > 0 && <ul className="list">{loose.map(row)}</ul>}
            </section>
          )}
          {section(
            content.kinds.resourcepack.title,
            looks,
            inOrder && (
              <p className="hint">When two change the same thing, the game uses the upper one.</p>
            ),
            inOrder,
          )}
          {section(content.kinds.shader.title, of("shader"), <ShaderHelp {...props} />)}
          {plans && (
            <Schematics
              pack={pack}
              schematics={plans}
              searching={searching}
              onChanged={() => void refresh()}
              onNotice={onNotice}
              onError={onError}
            />
          )}
          {section("Other files", of(null))}
        </>
      )}
      {editing && (
        <EditGroup
          pack={pack}
          group={editing === "new" ? null : editing}
          groups={contents?.groups ?? []}
          onSaved={() => void refresh()}
          onClose={() => setEditing(null)}
        />
      )}
      {asking && (
        <Dialog title={`Switch ${asking.title} off?`} onClose={() => setAsking(null)}>
          <p>
            These don't work without it, so they are switched off too:{" "}
            {asking.others.map((f) => f.title).join(", ")}.
          </p>
          <div className="buttons">
            <button onClick={() => setAsking(null)}>Cancel</button>
            <button
              className="primary"
              onClick={() => change([...asking.files, ...asking.others], false)}
            >
              Switch {asking.others.length + asking.files.length} off
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}

/** One file with its switch. Only drawn again when something about it changes. */
const FileRow = memo(function FileRow(props: {
  file: PackFile;
  /** Whether the game uses it. */
  used: boolean;
  /** The switch was flipped, and that isn't saved yet. */
  switching: boolean;
  sort: arranging.Sort;
  added: number | undefined;
  /** Whether a resource pack can go up. Null without buttons for that. */
  up: boolean | null;
  down: boolean;
  onFlip: (file: PackFile) => void;
  onMove: (file: PackFile, by: -1 | 1) => void;
  onRemove: (file: PackFile) => void;
  onOpen: (page: Viewing) => void;
  onError: (error: unknown) => void;
}) {
  const { file, used, sort, added } = props;
  const kind = content.kindOf(file);
  return (
    <li className={used ? undefined : "off"}>
      <Icon url={file.icon_url} title={file.title} />
      <div className="what">
        <FileTitle file={file} onOpen={props.onOpen} />
        <span>
          {!used && "Switched off · "}
          {sort === "size" && `${size(file.size)} · `}
          {sort === "added" && added !== undefined && `added ${ago(added)} · `}
          {file.version_number ?? file.path}
          {!file.project_id && " · not from Modrinth"}
          {file.automatic && " · needed by something else"}
          {file.pinned && " · won't be updated"}
        </span>
      </div>
      {props.up !== null && (
        <div className="order">
          <button
            aria-label={`Move ${file.title} up`}
            disabled={!props.up}
            onClick={() => props.onMove(file, -1)}
          >
            <Glyph name="lift" />
          </button>
          <button
            aria-label={`Move ${file.title} down`}
            disabled={!props.down}
            onClick={() => props.onMove(file, 1)}
          >
            <Glyph name="lower" />
          </button>
        </div>
      )}
      {kind && file.project_id && (
        <Heart item={{ ...file, project_id: file.project_id, kind }} onError={props.onError} />
      )}
      <input
        type="checkbox"
        role="switch"
        aria-label={`Use ${file.title}`}
        checked={used}
        onChange={() => props.onFlip(file)}
      />
      <button
        className="remove"
        aria-label={`Remove ${file.title}`}
        title="Remove"
        disabled={props.switching}
        onClick={() => props.onRemove(file)}
      >
        <Glyph name="bin" />
      </button>
    </li>
  );
});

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
