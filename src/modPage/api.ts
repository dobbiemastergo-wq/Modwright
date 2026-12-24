import { invoke } from "@tauri-apps/api/core";
import { type Loader, type Pack, reporting, type Step } from "../api";
import type { Kind } from "../contentApi";
import type { Update } from "../updateApi";

/** The texts and addresses in here are written by the author of the mod. */
export interface ProjectPage {
  id: string;
  title: string;
  description: string;
  /** Markdown that can have HTML in it. Only show it with `RichText`. */
  body: string;
  icon_url: string | null;
  downloads: number;
  followers: number;
  published: string;
  updated: string;
  categories: string[];
  license: { id: string; name: string; url: string | null } | null;
  /** The group that it belongs to. */
  organization: { id: string; name: string; icon_url: string | null } | null;
  /** The owner first. */
  members: { id: string; name: string; role: string; avatar_url: string | null }[];
  gallery: Picture[];
  source_url: string | null;
  issues_url: string | null;
  wiki_url: string | null;
  discord_url: string | null;
  donations: { id: string; url: string }[];
}

export interface Picture {
  /** A small version. */
  url: string;
  raw_url: string | null;
  title: string | null;
  description: string | null;
}

export interface VersionChoice {
  id: string;
  version_number: string;
  version_type: "release" | "beta" | "alpha";
  date_published: string;
  /** Like the body of the page. */
  changelog: string | null;
}

/** What Packyard has a page for. */
export type PageKind = Kind | "modpack";

export interface Found {
  project: string;
  kind: PageKind;
  title: string;
  icon_url: string | null;
  /** The id of the version that a link was about. */
  version: string | null;
}

export interface ModpackVersion extends VersionChoice {
  game_versions: string[];
  /** Modrinth's names for them. */
  loaders: string[];
}

export interface ModpackContents {
  /** By title. Without a kind, it has no page here. */
  items: { project: string; title: string; icon_url: string | null; kind: PageKind | null }[];
  /** Names of files that aren't on Modrinth. */
  elsewhere: string[];
}

/** Someone who makes things, or a group of people. */
export interface MakerRef {
  kind: "user" | "organization";
  id: string;
  name: string;
  icon_url: string | null;
}

export interface Maker extends MakerRef {
  about: string;
  /** The most downloaded first. */
  projects: {
    project_id: string;
    kind: PageKind;
    title: string;
    description: string;
    icon_url: string | null;
    downloads: number;
  }[];
  /** How many projects only Modrinth's website can show, such as plugins. */
  others: number;
}

/** A project on the map of another one. */
export interface Related {
  id: string;
  title: string;
  icon_url: string | null;
  /** Null for what can't be in a pack by itself, such as a data pack. */
  kind: Kind | null;
  /** Whether there is a version for the pack. */
  available: boolean;
  /** A mod inside another one can be unknown on Modrinth. */
  has_page: boolean;
}

export interface Link {
  from: string;
  to: string;
  kind: "required" | "optional" | "incompatible" | "embedded" | "unknown";
}

/** The project it is about comes first. */
export interface DependencyMap {
  projects: Related[];
  links: Link[];
  /** Files that it needs and that aren't on Modrinth. */
  elsewhere: string[];
}

export const projectPage = (project: string) => invoke<ProjectPage>("project_page", { project });
/** Newest first. */
export const versionChoices = (project: string, kind: Kind, minecraft: string, loader: Loader) =>
  invoke<VersionChoice[]>("version_choices", { project, kind, minecraft, loader });
/** Says what another version would do to the pack, without changing it. */
export const checkVersion = (
  id: string,
  path: string,
  version: string,
  onStep: (step: Step) => void,
) => invoke<Update>("check_version", { id, path, version, progress: reporting(onStep) });
/** Installs the version that was checked last. */
export const applyVersion = (id: string, path: string, onStep: (step: Step) => void) =>
  invoke<{ pack: Pack }>("apply_version", { id, path, progress: reporting(onStep) });
export const pinFile = (id: string, path: string, pinned: boolean) =>
  invoke<Pack>("pin_file", { id, path, pinned });
/** What a project needs in a pack, and what those need in turn. */
export const dependencyMap = (id: string, project: string, kind: Kind) =>
  invoke<DependencyMap>("dependency_map", { id, project, kind });
/** The project with this name in web addresses, if Packyard has a page for it. */
export const findPage = (name: string) => invoke<Found | null>("find_page", { name });
/** Newest first. */
export const modpackVersions = (project: string) =>
  invoke<ModpackVersion[]>("modpack_versions", { project });
/** What is in one version of a modpack. */
export const modpackContents = (version: string) =>
  invoke<ModpackContents>("modpack_contents", { version });
/** By name or id. */
export const findMaker = (kind: MakerRef["kind"], name: string) =>
  invoke<Maker>("maker", { kind, name });
export const openLink = (url: string) => invoke<void>("open_link", { url });
