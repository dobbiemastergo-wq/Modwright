import { useState } from "react";
import { loaderNames, type Pack } from "../api";
import type { Kind } from "../contentApi";
import { Glyph } from "../icons";
import type { VersionChoice } from "./api";
import { RichText } from "./RichText";

const PAGE = 15;
const types = { release: "Release", beta: "Beta", alpha: "Alpha" };

export const day = (date: string) =>
  new Date(date).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });

export function Versions(props: {
  pack: Pack;
  kind: Kind;
  versions: VersionChoice[] | null;
  /** The version in the pack. */
  current: string | null;
  busy: boolean;
  /** The version that is being installed. */
  installing: string | null;
  onChoose: (version: VersionChoice) => void;
  source: string | null | undefined;
  onLink: (link: string) => void;
}) {
  const { pack, kind, versions, current } = props;
  const [shown, setShown] = useState(PAGE);
  const target = `Minecraft ${pack.minecraft}${kind === "mod" ? ` and ${loaderNames[pack.loader]}` : ""}`;
  if (!versions) return <p className="none">Loading versions…</p>;
  if (!versions.length) return <p className="none">There is no version for {target}.</p>;
  return (
    <>
      <p className="versions-for">Versions for {target}, newest first.</p>
      <ul className="versions">
        {versions.slice(0, shown).map((version) => (
          <li key={version.id}>
            <div className="version-row">
              <div className="what">
                <strong>{version.version_number}</strong>
                <span>
                  <span className={`channel ${version.version_type}`}>
                    {types[version.version_type] ?? version.version_type}
                  </span>
                  {" · "}
                  {day(version.date_published)}
                </span>
              </div>
              {version.id === current ? (
                <span className="in-pack">
                  <Glyph name="check" />
                  In your pack
                </span>
              ) : (
                <button
                  aria-label={`Install ${version.version_number}`}
                  disabled={props.busy}
                  onClick={() => props.onChoose(version)}
                >
                  {version.id === props.installing ? "Installing…" : "Install"}
                </button>
              )}
            </div>
            {version.changelog && <Changelog {...props} text={version.changelog} />}
          </li>
        ))}
      </ul>
      {versions.length > shown && (
        <button className="more" onClick={() => setShown(shown + PAGE)}>
          Show more
        </button>
      )}
    </>
  );
}

function Changelog(props: {
  text: string;
  source: string | null | undefined;
  onLink: (link: string) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <details onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>What changed</summary>
      {open && <RichText text={props.text} source={props.source} onLink={props.onLink} />}
    </details>
  );
}
