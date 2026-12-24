import { useEffect, useState } from "react";
import * as api from "./api";
import "./findPacks.css";
import type { ExpectPack } from "./App";
import { downloads, useJobs } from "./downloads/downloads";
import { isActive } from "./downloads/queue";
import { FromCollection } from "./favourites/FromCollection";
import { Glyph } from "./icons";
import * as packsApi from "./packsApi";
import { JobProgress } from "./downloads/DownloadList";
import { FilterChoices, SearchTools } from "./search/FilterTools";
import { useFilter } from "./search/filters";
import { Icon } from "./ui";

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

/** Starts something that ends in a new pack. */
type Run = (task: {
  label: string;
  key: string;
  icon?: string | null;
  work: (onStep: (step: api.Step) => void) => Promise<api.Pack>;
}) => void;

/** The unfinished install with this key. */
function useInstalls() {
  const jobs = useJobs().filter((job) => isActive(job) && !job.task.pack);
  return (key: string) => jobs.find((job) => job.task.key === key);
}

/** Where to start looking, when the player already said what for. */
export interface FindStart {
  text?: string;
  /** A collection on Modrinth. */
  link?: string;
}

export function FindPacks(props: {
  start: FindStart;
  onBack: () => void;
  expectPack: ExpectPack;
  onError: (error: unknown) => void;
}) {
  const { onError } = props;
  const [tab, setTab] = useState<"modrinth" | "collection" | "app">(
    props.start.link ? "collection" : "modrinth",
  );
  const [versions, setVersions] = useState<string[]>([]);
  const [appPacks, setAppPacks] = useState<packsApi.AppPack[]>([]);

  useEffect(() => {
    packsApi.otherPacks().then(setAppPacks, onError);
    // Without the list, searching every version still works.
    api.minecraftVersions().then(setVersions, () => {});
  }, [onError]);

  const run: Run = (task) => {
    const arrived = props.expectPack();
    downloads.run({
      ...task,
      done: (pack) => arrived(pack, { text: `${pack.name} was added to your packs` }),
    });
  };

  return (
    <>
      <button className="quiet back" onClick={props.onBack}>
        <Glyph name="back" />
        Your packs
      </button>
      <h1>Find packs</h1>
      <div className="tabs">
        <button aria-pressed={tab === "modrinth"} onClick={() => setTab("modrinth")}>
          On Modrinth
        </button>
        <button aria-pressed={tab === "collection"} onClick={() => setTab("collection")}>
          From a collection
        </button>
        {appPacks.length > 0 && (
          <button aria-pressed={tab === "app"} onClick={() => setTab("app")}>
            From other launchers ({appPacks.length})
          </button>
        )}
      </div>
      {/* Kept while the other tab shows, so the search is still there after a look around. */}
      <div hidden={tab !== "modrinth"}>
        <OnModrinth
          run={run}
          versions={versions}
          text={props.start.text ?? ""}
          onError={onError}
        />
      </div>
      {tab === "collection" && (
        <FromCollection
          link={props.start.link ?? ""}
          versions={versions}
          expectPack={props.expectPack}
        />
      )}
      {tab === "app" && <FromApp packs={appPacks} run={run} />}
    </>
  );
}

function OnModrinth(props: {
  run: Run;
  versions: string[];
  /** What to search for at first. */
  text: string;
  onError: (error: unknown) => void;
}) {
  const installing = useInstalls();
  const { onError, versions } = props;
  const [text, setText] = useState(props.text);
  const [minecraft, setMinecraft] = useState<string | null>(null);
  const [page, setPage] = useState<api.SearchPage | null>(null);
  const [searching, setSearching] = useState(true);
  const filtering = useFilter("modpack");
  const { filter } = filtering;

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
        {page?.hits.map((hit) => {
          const job = installing(hit.project_id);
          return (
            <li key={hit.project_id}>
              <Icon url={hit.icon_url} title={hit.title} />
              <div className="what">
                <strong>{hit.title}</strong>
                <span className="description">{hit.description}</span>
                {job ? (
                  <JobProgress job={job} />
                ) : (
                  <span>
                    {hit.author} · {count.format(hit.downloads)} downloads
                  </span>
                )}
              </div>
              <button
                className="primary"
                aria-label={`Install ${hit.title}`}
                disabled={job !== undefined}
                onClick={() =>
                  props.run({
                    label: `Installing ${hit.title}`,
                    key: hit.project_id,
                    icon: hit.icon_url,
                    work: (onStep) => packsApi.installModpack(hit.project_id, minecraft, onStep),
                  })
                }
              >
                {job ? "Installing…" : "Install"}
              </button>
            </li>
          );
        })}
      </ul>
      {page && page.hits.length < page.total_hits && (
        <button className="more" disabled={searching} onClick={() => void more()}>
          {searching ? "Loading…" : "Show more"}
        </button>
      )}
    </>
  );
}

function FromApp(props: { packs: packsApi.AppPack[]; run: Run }) {
  const copying = useInstalls();
  const apps = [...new Set(props.packs.map((pack) => pack.app))];
  return (
    <>
      <p className="none">
        This copies a pack with its worlds and settings. The one in the other launcher stays as it
        is.
      </p>
      {apps.map((app) => (
        <section key={app} className="other-launcher" aria-label={packsApi.otherApps[app]}>
          <h2>{packsApi.otherApps[app]}</h2>
          <ul className="list">
            {props.packs
              .filter((pack) => pack.app === app)
              .map((pack) => (
                <AppPackRow
                  key={pack.folder}
                  pack={pack}
                  job={copying(`${app}/${pack.folder}`)}
                  run={props.run}
                />
              ))}
          </ul>
        </section>
      ))}
    </>
  );
}

function AppPackRow(props: {
  pack: packsApi.AppPack;
  job: ReturnType<ReturnType<typeof useInstalls>>;
  run: Run;
}) {
  const { pack, job } = props;
  return (
    <li>
      <Icon url={null} title={pack.name} />
      <div className="what">
        <strong>{pack.name}</strong>
        {job ? (
          <JobProgress job={job} />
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
          disabled={job !== undefined}
          onClick={() =>
            props.run({
              label: `Copying ${pack.name}`,
              key: `${pack.app}/${pack.folder}`,
              work: (onStep) => packsApi.bringOver(pack, onStep),
            })
          }
        >
          {job ? "Copying…" : "Copy"}
        </button>
      ) : (
        <span className="no-loader">Unknown mod loader</span>
      )}
    </li>
  );
}
