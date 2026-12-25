import { useEffect, useState } from "react";
import { loaderNames, type Loader, type Pack } from "../api";
import { JobProgress } from "../downloads/DownloadList";
import { type Run, useInstalls } from "../downloads/newPacks";
import { Heart } from "../favourites/Heart";
import { Glyph } from "../icons";
import { installModpack } from "../packsApi";
import { Chosen, Icon } from "../ui";
import { AddToPack } from "./AddToPack";
import * as api from "./api";
import type { Viewing } from "./ModPage";
import "./modPage.css";
import { ModpackMods } from "./ModpackMods";
import { PageFacts, PageNumbers } from "./PageFacts";
import { Gallery } from "./Gallery";
import { bestVersion, type Destination, followLink, inPack, type Subject } from "./pages";
import { RichText } from "./RichText";
import { Versions } from "./Versions";

type Tab = "about" | "pictures" | "mods" | "versions";

const several = (all: readonly string[]) =>
  all.length > 2 ? `${all.at(-1)} and ${all.length - 1} more` : all.join(" and ");
/** Such as `Fabric 1.21.1`. */
const describe = (version: api.ModpackVersion) => {
  const loaders = version.loaders.map((l) => loaderNames[l as Loader] ?? l);
  return `${loaders.join(" or ") || "Minecraft"} ${several(version.game_versions)}`;
};

/** The page of a modpack, or of a mod when no pack is open. */
export function FoundPage(props: {
  subject: Subject;
  packs: Pack[];
  run: Run;
  /** Where the button to go back leads. */
  back: string;
  onBack: () => void;
  onGo: (to: Destination) => void;
  /** Opens the page of a mod in a pack. */
  onVisit: (pack: string, page: Viewing) => void;
  onError: (error: unknown) => void;
}) {
  const { subject, onError, onGo } = props;
  const { project, kind } = subject;
  const isModpack = kind === "modpack";
  const [page, setPage] = useState<api.ProjectPage | null>(null);
  const [versions, setVersions] = useState<api.ModpackVersion[] | null>(null);
  const [chosen, setChosen] = useState(subject.version ?? null);
  const [tab, setTab] = useState<Tab>("about");
  const [adding, setAdding] = useState(false);
  const job = useInstalls()(project);

  useEffect(() => {
    let current = true;
    api.projectPage(project).then(
      (found) => current && setPage(found),
      (error) => current && onError(error),
    );
    if (isModpack) {
      api.modpackVersions(project).then(
        (found) => current && setVersions(found),
        (error) => current && onError(error),
      );
    }
    return () => {
      current = false;
    };
  }, [project, isModpack, onError]);

  const title = page?.title ?? subject.title;
  const icon_url = page?.icon_url ?? subject.icon_url;
  const pictures = page?.gallery ?? [];
  const version =
    versions?.find((v) => v.id === chosen) ??
    (versions && (bestVersion(versions, subject.minecraft) ?? bestVersion(versions, null)));
  const openLink = (link: string) => void followLink(link, project, onGo).catch(onError);

  function install(version: api.ModpackVersion) {
    setChosen(version.id);
    props.run({
      label: `Installing ${title}`,
      key: project,
      icon: icon_url,
      work: (onStep) => installModpack(project, null, version.id, onStep),
    });
  }

  const tabs: [Tab, string][] = [
    ["about", "Description"],
    ...(isModpack
      ? ([
          ["mods", "What's in it"],
          ["versions", "Versions and changes"],
        ] as [Tab, string][])
      : []),
    // Last, because it is only known later whether there are any.
    ...(pictures.length ? [["pictures", `Pictures (${pictures.length})`] as [Tab, string]] : []),
  ];

  return (
    <div className="mod-page">
      <button className="quiet back" onClick={props.onBack}>
        <Glyph name="back" />
        {props.back}
      </button>
      <section className="mod-head">
        <Icon url={icon_url} title={title} />
        <div className="mod-about">
          <h1>{title}</h1>
          <p>{page?.description}</p>
          {/* In place of this line, so that nothing below it moves while it is busy. */}
          {job ? <JobProgress job={job} /> : <PageNumbers page={page} onGo={onGo} />}
        </div>
        {kind !== "modpack" ? (
          <div className="buttons">
            <Heart item={{ project_id: project, kind, title, icon_url }} onError={onError} />
            <button className="primary big" onClick={() => setAdding(true)}>
              <Glyph name="plus" />
              Add to a pack
            </button>
          </div>
        ) : (
          <div className="buttons">
            {versions && versions.length > 0 && (
              <select
                aria-label="Version"
                value={version?.id}
                disabled={job !== undefined}
                onChange={(e) => setChosen(e.target.value)}
              >
                <Chosen />
                {versions.map((v) => (
                  <option key={v.id} value={v.id}>
                    {v.version_number} · {describe(v)}
                    {v.version_type !== "release" && ` (${v.version_type})`}
                  </option>
                ))}
              </select>
            )}
            <button
              className="primary big"
              disabled={!version || job !== undefined}
              onClick={() => version && install(version)}
            >
              <Glyph name="import" />
              {job ? "Installing…" : "Install"}
            </button>
          </div>
        )}
      </section>

      <div className="tabs page-tabs">
        {tabs.map(([name, text]) => (
          <button key={name} aria-pressed={tab === name} onClick={() => setTab(name)}>
            {text}
          </button>
        ))}
      </div>

      {tab === "versions" ? (
        <Versions
          of={title}
          versions={versions}
          current={null}
          busy={job !== undefined}
          installing={job ? chosen : null}
          about={(v) => describe(v as api.ModpackVersion)}
          onChoose={(v) => install(v as api.ModpackVersion)}
          source={page?.source_url}
          onLink={openLink}
        />
      ) : tab === "mods" ? (
        version ? (
          <ModpackMods key={version.id} version={version} onGo={onGo} onLink={openLink} />
        ) : (
          <p className="none">{versions ? "This modpack has nothing to install yet." : "Loading…"}</p>
        )
      ) : tab === "pictures" ? (
        <Gallery pictures={pictures} />
      ) : (
        <div className="mod-text">
          <section className="mod-panel">
            {page ? (
              <RichText text={page.body} source={page.source_url} onLink={openLink} />
            ) : (
              <p>Loading…</p>
            )}
          </section>
          <aside>{page && <PageFacts page={page} onGo={onGo} onLink={openLink} />}</aside>
        </div>
      )}

      {adding && kind !== "modpack" && (
        <AddToPack
          item={{ project_id: project, kind, title, icon_url }}
          packs={props.packs}
          onChoose={(pack) => {
            const page = inPack({ project, kind, title, icon_url });
            // A link can be about one version, which the player then sees in the list.
            const how = subject.version ? { tab: "versions" as const } : { add: true };
            if (page) props.onVisit(pack.id, { ...page, ...how });
          }}
          onClose={() => setAdding(false)}
        />
      )}
    </div>
  );
}
