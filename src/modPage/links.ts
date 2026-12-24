import type { MakerRef, ProjectPage } from "./api";
import { webLink } from "./pictures";

/**
 * Where a link in a text goes. Authors often copy theirs from GitHub, where a link like
 * `LICENSE` means a file next to it, so those go to the mod's source code.
 */
export function linkAddress(address: string | null | undefined, source?: string | null) {
  const isRelative = address && !/^([a-z][a-z\d+.-]*:|[/#?])/i.test(address.trim());
  if (!isRelative) return webLink(address);
  const code = webLink(source)?.match(/^https:\/\/github\.com\/[\w.-]+\/[\w.-]+/)?.[0];
  return code ? new URL(address, `${code.replace(/\.git$/, "")}/blob/HEAD/`).href : null;
}

/** The name of the project whose page on Modrinth this is. */
export function modrinthProject(link: string) {
  const { protocol, host, pathname, hash } = new URL(link);
  if (protocol !== "https:" || !/^(www\.)?modrinth\.com$/.test(host) || hash) return null;
  return pathname.match(/^\/(?:mod|modpack|resourcepack|shader|project)\/([\w!@$()`.+,"\-']+)\/?$/)?.[1] ?? null;
}

/** The person or group whose page on Modrinth this is. */
export function modrinthMaker(link: string): MakerRef | null {
  const { protocol, host, pathname } = new URL(link);
  if (protocol !== "https:" || !/^(www\.)?modrinth\.com$/.test(host)) return null;
  const [, kind, name] = pathname.match(/^\/(user|organization)\/([\w!@$()`.+,'-]+)\/?$/) ?? [];
  if (!name) return null;
  return { kind: kind as MakerRef["kind"], id: name, name, icon_url: null };
}

/** What a link to a heading calls it, the way GitHub and Modrinth do. */
export const anchorOf = (heading: string) =>
  heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");

const donations: Record<string, string> = {
  patreon: "Support on Patreon",
  "ko-fi": "Support on Ko-fi",
  paypal: "Donate with PayPal",
  github: "Sponsor on GitHub",
  bmac: "Buy them a coffee",
};

/** Every link the author gave, and the page on Modrinth itself. */
export function linksOf(project: string, page: ProjectPage | null) {
  const all: [string, string | null | undefined][] = [
    ["Modrinth", `https://modrinth.com/project/${project}`],
    ["Source code", page?.source_url],
    ["Report a problem", page?.issues_url],
    ["Wiki", page?.wiki_url],
    ["Discord", page?.discord_url],
    ...(page?.donations ?? []).map(
      ({ id, url }) => [donations[id] ?? "Donate", url] as [string, string],
    ),
  ];
  return all.flatMap(([name, url]) => {
    const link = webLink(url);
    return link ? [{ name, link }] : [];
  });
}
