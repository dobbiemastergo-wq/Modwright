import { useEffect, useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import "./content.css";
import * as content from "./contentApi";
import { Glyph } from "./icons";
import { ShaderQuestion } from "./ShaderQuestion";
import { tryMod } from "./trying/api";
import { Icon, RowProgress } from "./ui";

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

/** Where to switch something on in the game, which only the player can do. */
const inGame: Record<content.Kind, string | null> = {
  mod: null,
  resourcepack: "Switch it on in the game under Options, Resource Packs.",
  shader: "Switch it on in the game under Options, Video Settings, Shader Packs.",
};

interface Props {
  pack: api.Pack;
  onChange: (pack: api.Pack) => void;
  /** Asks before it removes the file. */
  onRemove: (file: api.PackFile) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

export function FindMods(props: Props) {
  // Without a mod loader, only resource packs do something.
  const kinds = props.pack.loader === "vanilla" ? (["resourcepack"] as const) : content.allKinds;
  const [picked, setPicked] = useState<content.Kind>("mod");
  const kind = kinds.find((k) => k === picked) ?? kinds[0];
  return (
    <>
      <div className="tabs kinds" role="group" aria-label="What to find">
        {kinds.map((k) => (
          <button key={k} aria-pressed={k === kind} onClick={() => setPicked(k)}>
            {content.kinds[k].title}
          </button>
        ))}
      </div>
      <Results key={kind} kind={kind} {...props} />
    </>
  );
}

function Results(props: Props & { kind: content.Kind }) {
  const { pack, kind, onError } = props;
  const [text, setText] = useState("");
  const [page, setPage] = useState<api.SearchPage | null>(null);
  const [searching, setSearching] = useState(true);
  const [adding, setAdding] = useState<{ id: string; step: api.Step | null } | null>(null);
  const [question, setQuestion] = useState<{
    hit: api.SearchHit;
    shaderMod: content.ShaderMod;
  } | null>(null);
  const { id, minecraft, loader } = pack;
  const { many } = content.kinds[kind];

  // Search shortly after typing stops, and ignore answers that arrive too late.
  useEffect(() => {
    let current = true;
    setSearching(true);
    const timer = setTimeout(() => {
      content
        .searchContent(kind, text, { minecraft, loader }, 0)
        .then((result) => current && setPage(result))
        .catch((error) => current && onError(error))
        .finally(() => current && setSearching(false));
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [kind, text, minecraft, loader, onError]);

  async function more() {
    if (!page) return;
    setSearching(true);
    try {
      const next = await content.searchContent(kind, text, pack, page.hits.length);
      setPage((now) =>
        // The search may have changed while this was loading.
        now === page ? { ...next, hits: [...page.hits, ...next.hits] } : now,
      );
    } catch (error) {
      onError(error);
    } finally {
      setSearching(false);
    }
  }

  async function start(hit: api.SearchHit) {
    if (kind !== "shader") return add(hit, false);
    setAdding({ id: hit.project_id, step: null });
    try {
      const shaderMod = await content.shaderMod(id);
      if (shaderMod.state === "ready") return await add(hit, false);
      setQuestion({ hit, shaderMod });
    } catch (error) {
      onError(error);
    } finally {
      setAdding(null);
    }
  }

  async function add(hit: api.SearchHit, withShaderMod: boolean, onTrial = false) {
    setQuestion(null);
    setAdding({ id: hit.project_id, step: null });
    try {
      const onStep = (step: api.Step) => setAdding((now) => now && { ...now, step });
      const result = onTrial
        ? await tryMod(id, hit.project_id, onStep)
        : await content.addContent(id, kind, hit.project_id, withShaderMod, onStep);
      props.onChange(result.pack);
      const also = result.also_added.length ? `, with ${result.also_added.join(" and ")}` : "";
      const text = [`Added ${hit.title}${also}.`, ...result.notes, inGame[kind]];
      if (onTrial) text.push("Play the pack, then choose if you keep it.");
      props.onNotice({ text: text.filter(Boolean).join(" ") });
    } catch (error) {
      onError(error);
    } finally {
      setAdding(null);
    }
  }

  const have = new Map(pack.files.map((f) => [f.project_id, f]));

  return (
    <>
      <div className="search">
        <Glyph name="search" />
        <input
          type="search"
          aria-label={`Search ${many}`}
          placeholder={`Search ${kind === "mod" ? `${api.loaderNames[loader]} mods` : many} for ${minecraft} on Modrinth`}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
      </div>
      {page?.hits.length === 0 && !searching && (
        <p className="none">
          No {many} found for this Minecraft version{kind === "mod" && " and loader"}.
        </p>
      )}
      <ul className="list" aria-busy={searching}>
        {page?.hits.map((hit) => {
          const file = have.get(hit.project_id);
          const busy = adding?.id === hit.project_id;
          return (
            <li key={hit.project_id}>
              <Icon url={hit.icon_url} title={hit.title} />
              <div className="what">
                <strong>{hit.title}</strong>
                <span className="description">{hit.description}</span>
                {busy ? (
                  <RowProgress label={`Adding ${hit.title}`} step={adding.step} />
                ) : (
                  <span>
                    {file && (
                      <>
                        <span className="have">
                          <Glyph name="check" />
                          In your pack
                        </span>
                        {" · "}
                      </>
                    )}
                    {hit.author} · {count.format(hit.downloads)} downloads
                  </span>
                )}
              </div>
              {file ? (
                <button
                  aria-label={`Remove ${hit.title}`}
                  disabled={adding !== null}
                  onClick={() => props.onRemove(file)}
                >
                  Remove
                </button>
              ) : (
                <>
                  {kind === "mod" && (
                    <button
                      className="try"
                      aria-label={`Try ${hit.title}`}
                      disabled={adding !== null}
                      onClick={() => void add(hit, false, true)}
                    >
                      Try
                    </button>
                  )}
                  <button
                    className="primary"
                    aria-label={`Add ${hit.title}`}
                    disabled={adding !== null}
                    onClick={() => void start(hit)}
                  >
                    {busy ? "Adding…" : "Add"}
                  </button>
                </>
              )}
            </li>
          );
        })}
      </ul>
      {page && page.hits.length < page.total_hits && (
        <button className="more" disabled={searching} onClick={() => void more()}>
          {searching ? "Loading…" : "Show more"}
        </button>
      )}
      {question && (
        <ShaderQuestion
          pack={pack}
          shader={question.hit.title}
          shaderMod={question.shaderMod}
          onAdd={(withShaderMod) => void add(question.hit, withShaderMod)}
          onClose={() => setQuestion(null)}
        />
      )}
    </>
  );
}
