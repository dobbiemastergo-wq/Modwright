import { useEffect, useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import { Glyph } from "./icons";
import { Icon, Progress, Status } from "./ui";

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

export function FindMods(props: {
  pack: api.Pack;
  onChange: (pack: api.Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack, onError } = props;
  const [text, setText] = useState("");
  const [page, setPage] = useState<api.SearchPage | null>(null);
  const [searching, setSearching] = useState(true);
  const [adding, setAdding] = useState<{ id: string; title: string; step: api.Step | null } | null>(
    null,
  );
  const { id, minecraft, loader } = pack;

  // Search shortly after typing stops, and ignore answers that arrive too late.
  useEffect(() => {
    let current = true;
    setSearching(true);
    const timer = setTimeout(() => {
      api
        .searchMods(text, { minecraft, loader }, 0)
        .then((result) => current && setPage(result))
        .catch((error) => current && onError(error))
        .finally(() => current && setSearching(false));
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [text, minecraft, loader, onError]);

  async function more() {
    if (!page) return;
    setSearching(true);
    try {
      const next = await api.searchMods(text, pack, page.hits.length);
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

  async function add(hit: api.SearchHit) {
    setAdding({ id: hit.project_id, title: hit.title, step: null });
    try {
      const result = await api.addMod(id, hit.project_id, (step) =>
        setAdding((now) => now && { ...now, step }),
      );
      props.onChange(result.pack);
      const also = result.also_added.length ? `, with ${result.also_added.join(" and ")}` : "";
      props.onNotice({ text: [`Added ${hit.title}${also}.`, ...result.notes].join(" ") });
    } catch (error) {
      onError(error);
    } finally {
      setAdding(null);
    }
  }

  const have = new Set(pack.files.map((f) => f.project_id));

  return (
    <>
      <div className="search">
        <Glyph name="search" />
        <input
          type="search"
          aria-label="Search mods"
          placeholder={`Search ${api.loaderNames[loader]} mods for ${minecraft} on Modrinth`}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
      </div>
      {adding && <Progress label={`Adding ${adding.title}`} step={adding.step} />}
      {page?.hits.length === 0 && !searching && (
        <p className="none">No mods found for this Minecraft version and loader.</p>
      )}
      <ul className="list" aria-busy={searching}>
        {page?.hits.map((hit) => (
          <li key={hit.project_id}>
            <Icon url={hit.icon_url} title={hit.title} />
            <div className="what">
              <strong>{hit.title}</strong>
              <span className="description">{hit.description}</span>
              <span>
                {hit.author} · {count.format(hit.downloads)} downloads
              </span>
            </div>
            {have.has(hit.project_id) ? (
              <Status kind="safe" text="In your pack" />
            ) : (
              <button
                className="primary"
                aria-label={`Add ${hit.title}`}
                disabled={adding !== null}
                onClick={() => void add(hit)}
              >
                {adding?.id === hit.project_id ? "Adding…" : "Add"}
              </button>
            )}
          </li>
        ))}
      </ul>
      {page && page.hits.length < page.total_hits && (
        <button className="more" disabled={searching} onClick={() => void more()}>
          {searching ? "Loading…" : "Show more"}
        </button>
      )}
    </>
  );
}
