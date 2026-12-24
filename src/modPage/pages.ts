import * as api from "./api";
import { modrinthMaker, modrinthProject } from "./links";
import type { Viewing } from "./ModPage";

/** A project whose page can open, with what is known about it already. */
export interface Subject {
  project: string;
  kind: api.PageKind;
  title: string;
  icon_url: string | null;
  /** The id of the version that it is about, or nothing for the best one. */
  version?: string | null;
  /** The Minecraft version that the player looks for. */
  minecraft?: string | null;
}

/** Where a page leads: to another project, or to who made it. */
export type Destination = Subject | { maker: api.MakerRef };

export const titleOf = (page: Viewing | Destination) =>
  "maker" in page ? page.maker.name : page.title;
export const keyOf = (page: Viewing | Destination) =>
  "maker" in page ? page.maker.id : page.project;

/** The page about a mod in a pack. Modpacks have one of their own. */
export function inPack(page: Subject): Viewing | null {
  const { project, kind, title, icon_url } = page;
  return kind === "modpack" ? null : { project, kind, title, icon_url };
}

/** Who a project is from: a group, or else the person who owns it. */
export function makerOf(page: api.ProjectPage): api.MakerRef | null {
  if (page.organization) return { kind: "organization", ...page.organization };
  const [owner] = page.members;
  return owner ? personOf(owner) : null;
}

export const personOf = ({ id, name, avatar_url }: api.ProjectPage["members"][number]) =>
  ({ kind: "user", id, name, icon_url: avatar_url }) as const;

/** Links to what Packyard has a page for stay in the app. The rest opens in the browser. */
export async function followLink(
  link: string,
  from: string | null,
  onGo: (to: Destination) => void,
) {
  const maker = modrinthMaker(link);
  if (maker) return onGo({ maker });
  const name = modrinthProject(link);
  const found = name && (await api.findPage(name).catch(() => null));
  if (found && found.project !== from) onGo(found);
  else await api.openLink(link);
}

/** The newest full release for a Minecraft version, or else the newest test version. */
export function bestVersion(
  versions: readonly api.ModpackVersion[],
  minecraft: string | null | undefined,
) {
  const fits = versions.filter((v) => !minecraft || v.game_versions.includes(minecraft));
  return fits.find((v) => v.version_type === "release") ?? fits[0] ?? null;
}

