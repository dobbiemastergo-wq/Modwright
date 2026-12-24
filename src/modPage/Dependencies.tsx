import { useEffect, useMemo, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { isOn, type Kind } from "../contentApi";
import { Glyph } from "../icons";
import { Icon } from "../ui";
import { useAddContent } from "../useAddContent";
import * as api from "./api";
import { arrange, card, isDrawn, missingFrom, neededFor, optionalFor } from "./layout";

interface Props {
  pack: Pack;
  project: string;
  kind: Kind;
  title: string;
  onOpen: (project: api.Related) => void;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

/** What a mod needs, what that needs in turn, and what else it says about other mods. */
export function Dependencies(props: Props) {
  const { pack, project, kind, title, onError } = props;
  const [map, setMap] = useState<api.DependencyMap | null>(null);
  const [failed, setFailed] = useState(false);
  // It goes by the versions in the pack, so it can change with those.
  useEffect(() => {
    let current = true;
    setFailed(false);
    api.dependencyMap(pack.id, project, kind).then(
      (found) => current && setMap(found),
      (error) => {
        if (!current) return;
        setFailed(true);
        onError(error);
      },
    );
    return () => {
      current = false;
    };
  }, [pack.id, pack.files, project, kind, onError]);

  if (!map) {
    return <p className="none">{failed ? "This couldn't be loaded." : "Making the map…"}</p>;
  }
  const from = map.projects[0]?.id;
  const clashesWith = (id: string) =>
    map.links.some((l) => l.from === from && l.to === id && l.kind === "incompatible");
  const clashes = map.projects.filter((p) => p.available && clashesWith(p.id));
  const hasMap = map.links.some(isDrawn);
  return (
    <div className="dependencies">
      <section className="mod-panel">
        <h2>What it needs</h2>
        {hasMap ? (
          <>
            <p className="map-key">
              <span>
                <i /> Needed, added for you
              </span>
              <span>
                <i className="optional" /> Optional, not added unless you choose it
              </span>
              {map.links.some((l) => l.kind === "embedded") && (
                <span>
                  <i className="embedded" /> Already inside the mod
                </span>
              )}
            </p>
            <Map {...props} map={map} />
          </>
        ) : (
          map.elsewhere.length === 0 && <p>{title} works without any other mods.</p>
        )}
        {map.elsewhere.length > 0 && (
          <p>It also needs {map.elsewhere.join(" and ")}, which isn't on Modrinth.</p>
        )}
      </section>
      {clashes.length > 0 && (
        <section className="mod-panel">
          <h2>Doesn't work with</h2>
          <Clashes {...props} all={clashes} />
        </section>
      )}
    </div>
  );
}

function Map(props: Props & { map: api.DependencyMap }) {
  const { map, pack } = props;
  const { places, lines, width, height } = useMemo(() => arrange(map), [map]);
  const needed = useMemo(() => neededFor(map), [map]);
  const [lit, setLit] = useState<string | null>(null);
  const start = map.projects[0].id;
  const optional = useMemo(() => optionalFor(map), [map]);
  const fileOf = (id: string) => pack.files.find((f) => f.project_id === id);
  const missing = missingFrom(map, (id) => {
    const file = fileOf(id);
    return file !== undefined && isOn(file);
  });
  const titleOf = (id?: string) => map.projects.find((p) => p.id === id)?.title;
  // What an optional one needs is only added together with that one.
  const comesAlong = (l: api.Link) => l.kind === "required" && needed.has(l.from);
  const look = (l: api.Link) => {
    if (l.kind === "embedded") return "embedded";
    return comesAlong(l) ? "required" : "optional";
  };
  const touches = (l: api.Link) => l.from === lit || l.to === lit;
  const near = new Set(lines.filter(touches).flatMap((l) => [l.from, l.to]));

  const isChoice = (p: api.Related) =>
    lines.some((l) => l.from === start && l.to === p.id && l.kind === "optional");

  function state(p: api.Related): [string, keyof typeof glyphs | null] {
    const file = fileOf(p.id);
    const owner = missing.get(p.id);
    if (file && isOn(file)) return ["In your pack", "good"];
    if (file) return ["Switched off", owner ? "bad" : null];
    if (p.id === start) return ["This one", null];
    if (!p.available) return ["No version for this pack", null];
    if (owner) return ["Missing", "bad"];
    if (needed.has(p.id)) return ["Comes along", null];
    if (isChoice(p)) return ["Optional", null];
    const holder = map.links.find((l) => l.to === p.id && l.kind === "embedded");
    if (holder) return [`Inside ${titleOf(holder.from)}`, null];
    return [`Comes with ${titleOf(optional.get(p.id))}`, null];
  }

  return (
    <div className="map-scroll">
      <div className={`map ${lit ? "lit" : ""}`} style={{ width, height: height + 14 }}>
        <svg width={width} height={height + 14} aria-hidden>
          {lines.map((l) => (
            <path
              key={`${l.from} ${l.to} ${l.kind}`}
              className={`${look(l)} ${touches(l) ? "near" : ""}`}
              d={l.path}
            />
          ))}
        </svg>
        <ul>
          {map.projects.map((p) => {
            const place = places.get(p.id);
            if (!place) return null;
            const [text, mark] = state(p);
            const owner = missing.get(p.id);
            const isWanted = owner !== undefined || isChoice(p);
            const canAdd = !fileOf(p.id) && p.available && p.kind && isWanted;
            return (
              <li
                key={p.id}
                className={`${p.id === start ? "start" : ""} ${near.has(p.id) ? "near" : ""}`}
                style={{ left: place.x, top: place.y, width: card.width, height: card.height }}
                onPointerEnter={() => setLit(p.id)}
                onPointerLeave={() => setLit(null)}
              >
                <button
                  className="map-card"
                  disabled={p.id === start || !p.has_page}
                  title={owner ? `${titleOf(owner)} needs ${p.title}` : `${p.title}: ${text}`}
                  onFocus={() => setLit(p.id)}
                  onBlur={() => setLit(null)}
                  onClick={() => props.onOpen(p)}
                >
                  <Icon url={p.icon_url} title={p.title} />
                  <span>
                    <strong>{p.title}</strong>
                    <small className={mark ?? ""}>
                      {mark && <Glyph name={glyphs[mark]} />}
                      <span>{text}</span>
                    </small>
                  </span>
                </button>
                {canAdd && (
                  <Add {...props} related={p} kind={p.kind!} />
                )}
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}

const glyphs = { good: "check", bad: "warning" } as const;

function Add(props: Props & { related: api.Related; kind: Kind }) {
  const { related } = props;
  const { adding, start, question } = useAddContent(props);
  const { busy } = adding(related.id);
  const { id, title, icon_url } = related;
  return (
    <>
      <button
        className="map-add"
        aria-label={busy ? `Adding ${title}` : `Add ${title}`}
        title={busy ? "Adding…" : "Add to pack"}
        disabled={busy}
        onClick={() => void start({ project_id: id, title, icon_url })}
      >
        <Glyph name={busy ? "more" : "plus"} />
      </button>
      {question}
    </>
  );
}

function Clashes(props: Props & { all: api.Related[] }) {
  return (
    <ul className="others">
      {props.all.map((p) => {
        const isIn = props.pack.files.some((f) => f.project_id === p.id && isOn(f));
        return (
          <li key={p.id}>
            <button onClick={() => props.onOpen(p)}>
              <Icon url={p.icon_url} title={p.title} />
              {p.title}
              {isIn && (
                <small className="bad">
                  <Glyph name="warning" />
                  In your pack
                </small>
              )}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
