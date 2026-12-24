import { useEffect, useRef, useState } from "react";
import type { Notice } from "../App";
import { loaderNames, type Pack, type PackFile } from "../api";
import { isOn, type Kind, kinds } from "../contentApi";
import { downloads, useJob, waitingFor } from "../downloads/downloads";
import { Heart } from "../favourites/Heart";
import { Glyph } from "../icons";
import { Dialog, Icon, Progress, Status } from "../ui";
import type { Update } from "../updateApi";
import { useAddContent } from "../useAddContent";
import * as api from "./api";
import { Dependencies } from "./Dependencies";
import { linksOf, modrinthProject } from "./links";
import "./modPage.css";
import { RichText } from "./RichText";
import { pictureAddress, webLink } from "./pictures";
import { day, Versions } from "./Versions";

/** What is known about a project before its page has loaded. */
export interface Viewing {
  project: string;
  kind: Kind;
  title: string;
  icon_url: string | null;
  /** The tab that was open, when going back to it. */
  tab?: Tab;
}

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });
type Tab = "about" | "pictures" | "dependencies" | "versions";

/** Everything Modrinth has about one mod, resource pack or shader, for one pack. */
export function ModPage(props: {
  pack: Pack;
  viewing: Viewing;
  onChange: (pack: Pack) => void;
  /** Asks before it removes the file. */
  onRemove: (file: PackFile) => void;
  /** Where the button to go back leads. */
  back: string;
  onBack: () => void;
  /** Opens the page of another project, and remembers the tab of this one. */
  onOpen: (page: Viewing, tab: Tab) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack, viewing, onError } = props;
  const { project, kind } = viewing;
  const { minecraft, loader } = pack;
  const [page, setPage] = useState<api.ProjectPage | null>(null);
  const [versions, setVersions] = useState<api.VersionChoice[] | null>(null);
  const [tab, setTab] = useState<Tab>(viewing.tab ?? "about");
  const [saving, setSaving] = useState(false);
  const [chosen, setChosen] = useState<string | null>(null);
  const [asking, setAsking] = useState<{ update: Update; file: PackFile } | null>(null);
  const { adding, start, question } = useAddContent({ ...props, kind });
  const { busy: isAdding, job: addJob } = adding(project);
  const changeKey = `version ${project}`;
  const changeJob = useJob(changeKey, pack.id);
  const job = addJob ?? changeJob;

  // Its answer is a question on this page.
  const checking = useRef(0);
  useEffect(() => () => downloads.cancel(checking.current), []);

  useEffect(() => {
    let current = true;
    api.projectPage(project).then(
      (found) => current && setPage(found),
      (error) => current && onError(error),
    );
    api.versionChoices(project, kind, minecraft, loader).then(
      (found) => current && setVersions(found),
      (error) => current && onError(error),
    );
    return () => {
      current = false;
    };
  }, [project, kind, minecraft, loader, onError]);

  const title = page?.title ?? viewing.title;
  const file = pack.files.find((f) => f.project_id === project);
  const working = saving || isAdding || changeJob !== null;
  const pictures = page?.gallery ?? [];

  function choose(version: api.VersionChoice) {
    setChosen(version.id);
    const icon_url = viewing.icon_url;
    if (!file) return void start({ project_id: project, title, icon_url, version: version.id });
    checking.current = downloads.run({
      label: `Checking ${title} ${version.version_number}`,
      pack,
      check: true,
      hide: "after",
      key: changeKey,
      work: (onStep) => api.checkVersion(pack.id, file.path, version.id, onStep),
      done: (update) => {
        if (update.risk === "safe") apply(update, file);
        else setAsking({ update, file });
      },
    });
  }

  function apply(update: Update, file: PackFile) {
    downloads.run({
      label: `Changing ${title} to ${update.to}`,
      pack,
      icon: viewing.icon_url,
      key: changeKey,
      work: (onStep) => api.applyVersion(pack.id, file.path, onStep),
      done: ({ pack: changed }) => {
        props.onChange(changed);
        const isNewest = versions?.[0]?.version_number === update.to;
        const stay =
          isNewest || file.pinned ? "" : ` To stay on it, choose "Don't update this ${one(kind)}".`;
        props.onNotice({
          text: `${title} is now version ${update.to}. The pack was backed up first.${stay}`,
          stay: stay !== "",
        });
      },
    });
  }

  async function pin(file: PackFile) {
    setChosen(null);
    setSaving(true);
    try {
      props.onChange(await api.pinFile(pack.id, file.path, !file.pinned));
    } catch (error) {
      onError(error);
    } finally {
      setSaving(false);
    }
  }

  /** Links to other mods stay in Packyard, and the rest opens in the browser. */
  async function openLink(link: string) {
    try {
      const name = modrinthProject(link);
      const found = name && (await api.findProject(name).catch(() => null));
      if (found && found.id !== project) visit(found);
      else await api.openLink(link);
    } catch (error) {
      onError(error);
    }
  }
  function visit({ id, kind, title, icon_url }: api.Related) {
    if (kind) props.onOpen({ project: id, kind, title, icon_url }, tab);
    else void openLink(`https://modrinth.com/project/${id}`);
  }

  const tabs: [Tab, string][] = [
    ["about", "Description"],
    ...(pictures.length ? [["pictures", `Pictures (${pictures.length})`] as [Tab, string]] : []),
    ["dependencies", "Dependencies"],
    ["versions", "Versions and changes"],
  ];

  return (
    <div className="mod-page">
      <button className="quiet back" onClick={props.onBack}>
        <Glyph name="back" />
        {props.back}
      </button>
      <section className="mod-head">
        <Icon url={page?.icon_url ?? viewing.icon_url} title={title} />
        <div className="mod-about">
          <h1>{title}</h1>
          <p>{page?.description}</p>
          <p className="facts">
            {page?.members[0] && `By ${page.members[0].name} · `}
            {page &&
              `${count.format(page.downloads)} downloads · ${count.format(page.followers)} followers · Updated ${day(page.updated)}`}
          </p>
        </div>
        <div className="buttons">
          <Heart
            item={{ project_id: project, kind, title, icon_url: page?.icon_url ?? viewing.icon_url }}
            onError={onError}
          />
          {file ? (
            <button disabled={working} onClick={() => props.onRemove(file)}>
              Remove
            </button>
          ) : (
            <>
              {kind === "mod" && (
                <button
                  className="big"
                  disabled={working || versions?.length === 0}
                  onClick={() => {
                    setChosen(null);
                    void start({ project_id: project, title, icon_url: viewing.icon_url }, true);
                  }}
                >
                  Try it
                </button>
              )}
              <button
                className="primary big"
                disabled={working || versions?.length === 0}
                onClick={() => {
                  setChosen(null);
                  void start({ project_id: project, title, icon_url: viewing.icon_url });
                }}
              >
                <Glyph name="plus" />
                {isAdding ? "Adding…" : "Add to pack"}
              </button>
            </>
          )}
        </div>
        {file && (
          <div className="mod-in-pack">
            <span className="in-pack">
              <Glyph name="check" />
              {isOn(file) ? "In your pack" : "In your pack, switched off"}
              {file.version_number && `: ${file.version_number}`}
            </span>
            <label>
              Don't update this {one(kind)}
              <input
                type="checkbox"
                role="switch"
                checked={file.pinned ?? false}
                disabled={working}
                onChange={() => void pin(file)}
              />
            </label>
          </div>
        )}
      </section>

      <div className="mod-progress">
        {job && <Progress label={waitingFor(job) ?? job.task.label} step={job.step} />}
      </div>

      <div className="tabs">
        {tabs.map(([name, text]) => (
          <button key={name} aria-pressed={tab === name} onClick={() => setTab(name)}>
            {text}
          </button>
        ))}
      </div>

      {tab === "versions" ? (
        <Versions
          pack={pack}
          kind={kind}
          versions={versions}
          current={file?.version_id ?? null}
          busy={working}
          installing={working ? chosen : null}
          onChoose={choose}
          source={page?.source_url}
          onLink={openLink}
        />
      ) : tab === "dependencies" ? (
        <Dependencies {...props} project={project} kind={kind} title={title} onOpen={visit} />
      ) : tab === "pictures" ? (
        <Pictures pictures={pictures} />
      ) : (
        <div className="mod-text">
          <section className="mod-panel">
            {page ? <RichText text={page.body} source={page.source_url} onLink={openLink} /> : <p>Loading…</p>}
          </section>
          <aside>
            {page && (
              <Facts page={page} kind={kind} pack={pack} versions={versions} onLink={openLink} />
            )}
          </aside>
        </div>
      )}

      {question}
      {asking && (
        <VersionQuestion
          title={title}
          update={asking.update}
          onClose={() => setAsking(null)}
          onInstall={() => {
            setAsking(null);
            apply(asking.update, asking.file);
          }}
        />
      )}
    </div>
  );
}

/** The column next to the description. */
function Facts(props: {
  page: api.ProjectPage;
  kind: Kind;
  pack: Pack;
  versions: api.VersionChoice[] | null;
  onLink: (link: string) => void;
}) {
  const { page, kind, pack, versions, onLink } = props;
  const licenseLink = webLink(page.license?.url);
  const target = `Minecraft ${pack.minecraft}${kind === "mod" ? ` on ${loaderNames[pack.loader]}` : ""}`;
  const license = page.license?.name || page.license?.id.replace(/^LicenseRef-/, "");
  return (
    <>
      <h2>Your pack</h2>
      {versions && (
        <Status
          kind={versions.length ? "safe" : "bad"}
          text={`${versions.length ? "Works with" : "No version for"} ${target}`}
        />
      )}
      <h2>Links</h2>
      <div className="links">
        {linksOf(page.id, page).map(({ name, link }) => (
          <button key={link} className="quiet" title={link} onClick={() => onLink(link)}>
            {name}
          </button>
        ))}
      </div>
      {page.categories.length > 0 && (
        <>
          <h2>Tags</h2>
          <div className="tags">
            {page.categories.map((tag) => (
              <span key={tag}>{tag.replaceAll("-", " ")}</span>
            ))}
          </div>
        </>
      )}
      {page.members.length > 0 && (
        <>
          <h2>Made by</h2>
          <ul className="members">
            {page.members.slice(0, 8).map((m) => (
              <li key={m.name}>
                <button
                  title={`${m.name} on Modrinth`}
                  onClick={() => onLink(`https://modrinth.com/user/${encodeURIComponent(m.name)}`)}
                >
                  <Icon url={pictureAddress(m.avatar_url)} title={m.name} />
                  <span>
                    <strong>{m.name}</strong>
                    <small>{m.role}</small>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      <h2>Details</h2>
      <p>Published {day(page.published)}</p>
      <p>Updated {day(page.updated)}</p>
      {license &&
        (licenseLink ? (
          <button className="quiet licence" title={licenseLink} onClick={() => onLink(licenseLink)}>
            Licence: {license}
          </button>
        ) : (
          <p>Licence: {license}</p>
        ))}
    </>
  );
}

const one = (kind: Kind) => kinds[kind].many.replace(/s$/, "");

/** Shown when the check of a chosen version found something. */
function VersionQuestion(props: {
  title: string;
  update: Update;
  onInstall: () => void;
  onClose: () => void;
}) {
  const { update } = props;
  const breaks = update.risk === "would_break";
  const name = `${props.title} ${update.to}`;
  return (
    <Dialog
      title={breaks ? `${name} would break your pack` : `Install ${name}?`}
      onClose={props.onClose}
    >
      <ul className="plain">
        {update.reasons.map((reason) => (
          <li key={reason}>{reason}</li>
        ))}
      </ul>
      <div className="buttons">
        <button onClick={props.onClose}>{breaks ? "Close" : "Cancel"}</button>
        {!breaks && (
          <button className="primary" onClick={props.onInstall}>
            Install anyway
          </button>
        )}
      </div>
    </Dialog>
  );
}

function Pictures({ pictures }: { pictures: api.Picture[] }) {
  const [open, setOpen] = useState<api.Picture | null>(null);
  return (
    <>
      <div className="gallery">
        {pictures.map((picture, i) => (
          <button key={picture.url} onClick={() => setOpen(picture)}>
            <img
              src={pictureAddress(picture.url) ?? undefined}
              alt={picture.title ?? `Picture ${i + 1}`}
              loading="lazy"
            />
            {picture.title && <span>{picture.title}</span>}
          </button>
        ))}
      </div>
      {open && (
        <Dialog title={open.title ?? "Picture"} closeBeside onClose={() => setOpen(null)}>
          <img
            className="large-picture"
            src={pictureAddress(open.raw_url ?? open.url) ?? undefined}
            alt=""
          />
          {open.description && <p>{open.description}</p>}
          <div className="buttons">
            <button onClick={() => setOpen(null)}>Close</button>
          </div>
        </Dialog>
      )}
    </>
  );
}
