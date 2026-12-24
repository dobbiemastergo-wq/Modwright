import { useEffect, useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import "./content.css";
import * as content from "./contentApi";
import { Glyph } from "./icons";
import { JobProgress } from "./downloads/DownloadList";
import type { Viewing } from "./modPage/ModPage";
import { OpenPage } from "./modPage/OpenPage";
import { FilterChoices, SearchTools } from "./search/FilterTools";
import { useFilter } from "./search/filters";
import { Icon } from "./ui";
import { useAddContent } from "./useAddContent";

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

interface Props {
  pack: api.Pack;
  onChange: (pack: api.Pack) => void;
  /** Asks before it removes the file. */
  onRemove: (file: api.PackFile) => void;
  onOpen: (page: Viewing) => void;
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
  const filtering = useFilter(kind);
  const { filter } = filtering;
  const { adding, start, question } = useAddContent(props);
  const { minecraft, loader } = pack;
  const { many } = content.kinds[kind];

  // Search shortly after typing stops, and ignore answers that arrive too late.
  useEffect(() => {
    let current = true;
    setSearching(true);
    const timer = setTimeout(() => {
      content
        .searchContent(kind, text, { minecraft, loader }, filter, 0)
        .then((result) => current && setPage(result))
        .catch((error) => current && onError(error))
        .finally(() => current && setSearching(false));
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [kind, text, minecraft, loader, filter, onError]);

  async function more() {
    if (!page) return;
    setSearching(true);
    try {
      const next = await content.searchContent(kind, text, pack, filter, page.hits.length);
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

  const have = new Map(pack.files.map((f) => [f.project_id, f]));

  return (
    <>
      <div className="search-row">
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
        <SearchTools filtering={filtering} />
      </div>
      <FilterChoices filtering={filtering} />
      {page?.hits.length === 0 && !searching && (
        <p className="none">
          No {many} found for this Minecraft version{kind === "mod" && " and loader"}
          {filtering.count > 0 && " with these filters"}.
        </p>
      )}
      <ul className="list" aria-busy={searching}>
        {page?.hits.map((hit) => {
          const file = have.get(hit.project_id);
          const { busy, job } = adding(hit.project_id);
          return (
            <li key={hit.project_id}>
              <Icon url={hit.icon_url} title={hit.title} />
              <div className="what">
                <OpenPage
                  title={hit.title}
                  onOpen={() =>
                    props.onOpen({
                      project: hit.project_id,
                      kind,
                      title: hit.title,
                      icon_url: hit.icon_url,
                    })
                  }
                />
                <span className="description">{hit.description}</span>
                {job ? (
                  <JobProgress job={job} />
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
                      disabled={busy}
                      onClick={() => void start(hit, true)}
                    >
                      Try
                    </button>
                  )}
                  <button
                    className="primary"
                    aria-label={`Add ${hit.title}`}
                    disabled={busy}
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
      {question}
    </>
  );
}
