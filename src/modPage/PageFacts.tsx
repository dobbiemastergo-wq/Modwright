import { Icon } from "../ui";
import type { ProjectPage } from "./api";
import { linksOf } from "./links";
import { MakerLink } from "./MakerLink";
import { type Destination, makerOf, personOf } from "./pages";
import { pictureAddress, webLink } from "./pictures";
import { day } from "./Versions";

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

/** The line under the title of a page. */
export function PageNumbers(props: {
  page: ProjectPage | null;
  onGo: (to: Destination) => void;
}) {
  const { page } = props;
  const maker = page && makerOf(page);
  return (
    <p className="facts">
      {maker && (
        <>
          By <MakerLink maker={maker} onOpen={(maker) => props.onGo({ maker })} />
          {" · "}
        </>
      )}
      {page &&
        `${count.format(page.downloads)} downloads · ${count.format(page.followers)} followers · Updated ${day(page.updated)}`}
    </p>
  );
}

/** The column next to a description. */
export function PageFacts(props: {
  page: ProjectPage;
  onGo: (to: Destination) => void;
  onLink: (link: string) => void;
}) {
  const { page, onGo, onLink } = props;
  const group = page.organization;
  const licenseLink = webLink(page.license?.url);
  const license = page.license?.name || page.license?.id.replace(/^LicenseRef-/, "");
  return (
    <>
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
      {(group || page.members.length > 0) && (
        <>
          <h2>Made by</h2>
          <ul className="members">
            {group && (
              <li>
                <button
                  title={`Everything by ${group.name}`}
                  onClick={() => onGo({ maker: { kind: "organization", ...group } })}
                >
                  <Icon url={pictureAddress(group.icon_url)} title={group.name} />
                  <span>
                    <strong>{group.name}</strong>
                    <small>Group</small>
                  </span>
                </button>
              </li>
            )}
            {page.members.slice(0, 8).map((m) => (
              <li key={m.id}>
                <button
                  title={`Everything by ${m.name}`}
                  onClick={() => onGo({ maker: personOf(m) })}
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
