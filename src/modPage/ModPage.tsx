import { useEffect, useState } from "react";
import type { Notice } from "../App";
import { loaderNames, type Pack, type PackFile, type Step } from "../api";
import { isOn, type Kind, kinds } from "../contentApi";
import { Glyph } from "../icons";
import { Dialog, Icon, Progress, Status } from "../ui";
import type { Update } from "../updateApi";
import { useAddContent } from "../useAddContent";
import * as api from "./api";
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
}

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });
type Tab = "about" | "pictures" | "versions";

/** Everything Modrinth has about one mod, resource pack or shader, for one pack. */
export function ModPage(props: {
  pack: Pack;
  viewing: Viewing;
  onChange: (pack: Pack) => void;
  /** Asks before it removes the file. */
  onRemove: (file: PackFile) => void;
  onBack: () => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack, viewing, onError } = props;
  const { project, kind } = viewing;
  const { minecraft, loader } = pack;
  const [page, setPage] = useState<api.ProjectPage | null>(null);
  const [versions, setVersions] = useState<api.VersionChoice[] | null>(null);
  const [tab, setTab] = useState<Tab>("about");
  const [busy, setBusy] = useState<{ label: string; step: Step | null } | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [asking, setAsking] = useState<{ update: Update; file: PackFile } | null>(null);
  const { adding, start, question } = useAddContent({ ...props, kind });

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
  const working = busy !== null || adding !== null;
  const pictures = page?.gallery ?? [];

  async function work(label: string, job: () => Promise<void>) {
    setBusy({ label, step: null });
    try {
      await job();
    } catch (error) {
      onError(error);
    } finally {
      setBusy(null);
    }
  }

  function choose(version: api.VersionChoice) {
    setChosen(version.id);
    if (!file) return void start({ project_id: project, title, version: version.id });
    const label = `Checking ${title} ${version.version_number}`;
    void work(label, async () => {
      const onStep = (step: Step) => setBusy({ label, step });
      const update = await api.checkVersion(pack.id, file.path, version.id, onStep);
      if (update.risk === "safe") await apply(update, file);
      else setAsking({ update, file });
    });
  }

  async function apply(update: Update, file: PackFile) {
    const { pack: changed } = await api.applyVersion(pack.id, file.path);
    props.onChange(changed);
    const isNewest = versions?.[0]?.version_number === update.to;
    const stay =
      isNewest || file.pinned ? "" : ` To stay on it, choose "Don't update this ${one(kind)}".`;
    props.onNotice({
      text: `${title} is now version ${update.to}. The pack was backed up first.${stay}`,
      stay: stay !== "",
    });
  }

  const pin = (file: PackFile) =>
    work("Saving", async () => {
      setChosen(null);
      props.onChange(await api.pinFile(pack.id, file.path, !file.pinned));
    });

  const links = (
    [
      ["Modrinth", `https://modrinth.com/project/${project}`],
      ["Source code", page?.source_url],
      ["Report a problem", page?.issues_url],
      ["Wiki", page?.wiki_url],
      ["Discord", page?.discord_url],
    ] as const
  ).flatMap(([name, url]) => {
    const link = webLink(url ?? null);
    return link ? [{ name, link }] : [];
  });
  const tabs: [Tab, string][] = [
    ["about", "Description"],
    ...(pictures.length ? [["pictures", `Pictures (${pictures.length})`] as [Tab, string]] : []),
    ["versions", "Versions and changes"],
  ];

  return (
    <div className="mod-page">
      <button className="quiet back" onClick={props.onBack}>
        <Glyph name="back" />
        {pack.name}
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
                    void start({ project_id: project, title }, true);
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
                  void start({ project_id: project, title });
                }}
              >
                <Glyph name="plus" />
                {adding ? "Adding…" : "Add to pack"}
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
        {adding ? (
          <Progress label={`Adding ${title}`} step={adding.step} />
        ) : (
          busy && busy.label !== "Saving" && <Progress {...busy} />
        )}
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
          onError={onError}
        />
      ) : tab === "pictures" ? (
        <Pictures pictures={pictures} />
      ) : (
        <div className="mod-text">
          <section className="mod-panel">
            {page ? <RichText text={page.body} onError={onError} /> : <p>Loading…</p>}
          </section>
          <aside>
            {page && <Facts page={page} kind={kind} pack={pack} versions={versions} />}
            <h2>Links</h2>
            {links.map(({ name, link }) => (
              <button
                key={name}
                className="quiet"
                title={link}
                onClick={() => void api.openLink(link).catch(onError)}
              >
                {name}
              </button>
            ))}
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
            void work(`Installing ${title}`, () => apply(asking.update, asking.file));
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
}) {
  const { page, kind, pack, versions } = props;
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
                <Icon url={pictureAddress(m.avatar_url)} title={m.name} />
                <div>
                  <strong>{m.name}</strong>
                  <span>{m.role}</span>
                </div>
              </li>
            ))}
          </ul>
        </>
      )}
      <h2>Details</h2>
      <p>Published {day(page.published)}</p>
      <p>Updated {day(page.updated)}</p>
      {license && <p>Licence: {license}</p>}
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
        <Dialog title={open.title ?? "Picture"} onClose={() => setOpen(null)}>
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
