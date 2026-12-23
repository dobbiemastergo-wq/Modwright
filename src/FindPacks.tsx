import { useEffect, useState } from "react";
import * as api from "./api";
import "./findPacks.css";
import { Glyph } from "./icons";
import * as packsApi from "./packsApi";
import { FilterChoices, SearchTools } from "./search/FilterTools";
import { useFilter } from "./search/filters";
import { Icon, RowProgress } from "./ui";

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

/** Runs one thing at a time that ends in a new pack. */
type Run = (label: string, key: string, work: Work) => void;
type Busy = { label: string; key: string; step: api.Step | null } | null;
type Work = (onStep: (step: api.Step) => void) => Promise<api.Pack>;

export function FindPacks(props: {
  onBack: () => void;
  onAdded: (pack: api.Pack, text: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const { onError } = props;
  const [tab, setTab] = useState<"modrinth" | "app">("modrinth");
  const [appPacks, setAppPacks] = useState<packsApi.AppPack[]>([]);
  const [busy, setBusy] = useState<Busy>(null);

  useEffect(() => {
    packsApi.modrinthAppPacks().then(setAppPacks, onError);
  }, [onError]);

  const run: Run = (label, key, work) => {
    setBusy({ label, key, step: null });
    work((step) => setBusy((now) => now && { ...now, step }))
      .then((pack) => props.onAdded(pack, `${pack.name} was added to your packs`))
      .catch(onError)
      .finally(() => setBusy(null));
  };

  return (
    <>
      <button className="quiet back" onClick={props.onBack} disabled={busy !== null}>
        <Glyph name="back" />
        Your packs
      </button>
      <h1>Find packs</h1>
      <div className="tabs">
        <button aria-pressed={tab === "modrinth"} onClick={() => setTab("modrinth")}>
          On Modrinth
        </button>
        {appPacks.length > 0 && (
          <button aria-pressed={tab === "app"} onClick={() => setTab("app")}>
            From the Modrinth App ({appPacks.length})
          </button>
        )}
      </div>
      {/* Kept while the other tab shows, so the search is still there after a look around. */}
      <div hidden={tab !== "modrinth"}>
        <OnModrinth busy={busy} run={run} onError={onError} />
      </div>
      {tab === "app" && <FromApp packs={appPacks} busy={busy} run={run} />}
    </>
  );
}

function OnModrinth(props: {
  busy: Busy;
  run: Run;
  onError: (error: unknown) => void;
}) {
  const { onError } = props;
  const [text, setText] = useState("");
  const [versions, setVersions] = useState<string[]>([]);
  const [minecraft, setMinecraft] = useState<string | null>(null);
  const [page, setPage] = useState<api.SearchPage | null>(null);
  const [searching, setSearching] = useState(true);
  const filtering = useFilter("modpack");
  const { filter } = filtering;

  useEffect(() => {
    // Without the list, searching every version still works.
    api.minecraftVersions().then(setVersions, () => {});
  }, []);

  // Search shortly after typing stops, and ignore answers that arrive too late.
  useEffect(() => {
    let current = true;
    setSearching(true);
    const timer = setTimeout(() => {
      packsApi
        .searchModpacks(text, minecraft, filter, 0)
        .then((result) => current && setPage(result))
        .catch((error) => current && onError(error))
        .finally(() => current && setSearching(false));
    }, 300);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [text, minecraft, filter, onError]);

  async function more() {
    if (!page) return;
    setSearching(true);
    try {
      const next = await packsApi.searchModpacks(text, minecraft, filter, page.hits.length);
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

  return (
    <>
      <div className="search-row">
        <div className="search">
          <Glyph name="search" />
          <input
            type="search"
            aria-label="Search modpacks"
            placeholder="Search modpacks on Modrinth"
            value={text}
            onChange={(e) => setText(e.target.value)}
            autoFocus
          />
        </div>
        <select
          aria-label="Minecraft version"
          value={minecraft ?? ""}
          onChange={(e) => setMinecraft(e.target.value || null)}
        >
          <option value="">Any Minecraft version</option>
          {versions.map((v) => (
            <option key={v}>{v}</option>
          ))}
        </select>
        <SearchTools filtering={filtering} />
      </div>
      <FilterChoices filtering={filtering} />
      {page?.hits.length === 0 && !searching && <p className="none">No modpacks found.</p>}
      <ul className="list" aria-busy={searching}>
        {page?.hits.map((hit) => (
          <li key={hit.project_id}>
            <Icon url={hit.icon_url} title={hit.title} />
            <div className="what">
              <strong>{hit.title}</strong>
              <span className="description">{hit.description}</span>
              {props.busy?.key === hit.project_id ? (
                <RowProgress label={props.busy.label} step={props.busy.step} />
              ) : (
                <span>
                  {hit.author} · {count.format(hit.downloads)} downloads
                </span>
              )}
            </div>
            <button
              className="primary"
              aria-label={`Install ${hit.title}`}
              disabled={props.busy !== null}
              onClick={() =>
                props.run(`Installing ${hit.title}`, hit.project_id, (onStep) =>
                  packsApi.installModpack(hit.project_id, minecraft, onStep),
                )
              }
            >
              {props.busy?.key === hit.project_id ? "Installing…" : "Install"}
            </button>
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

function FromApp(props: { packs: packsApi.AppPack[]; busy: Busy; run: Run }) {
  return (
    <>
      <p className="none">
        This copies a pack with its worlds and settings. The one in the Modrinth App stays as it
        is.
      </p>
      <ul className="list">
        {props.packs.map((pack) => (
          <li key={pack.folder}>
            <Icon url={null} title={pack.name} />
            <div className="what">
              <strong>{pack.name}</strong>
              {props.busy?.key === pack.folder ? (
                <RowProgress label={props.busy.label} step={props.busy.step} />
              ) : (
                <span>
                  {pack.loader ? api.loaderNames[pack.loader] : "Minecraft"} {pack.minecraft}
                  {/* Packs can share a name, but never a folder. */}
                  {pack.folder !== pack.name && ` · folder ${pack.folder}`}
                </span>
              )}
            </div>
            {pack.loader ? (
              <button
                className="primary"
                aria-label={`Copy ${pack.name}`}
                disabled={props.busy !== null}
                onClick={() =>
                  props.run(`Copying ${pack.name}`, pack.folder, (onStep) =>
                    packsApi.bringOver(pack.folder, onStep),
                  )
                }
              >
                {props.busy?.key === pack.folder ? "Copying…" : "Copy"}
              </button>
            ) : (
              <span className="no-loader">Unknown mod loader</span>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}
