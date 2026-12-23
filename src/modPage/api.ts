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
  updated: string;
  gallery: Picture[];
  source_url: string | null;
  issues_url: string | null;
  wiki_url: string | null;
  discord_url: string | null;
}

export interface Picture {
  url: string;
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
export const applyVersion = (id: string, path: string) =>
  invoke<{ pack: Pack }>("apply_version", { id, path });
export const pinFile = (id: string, path: string, pinned: boolean) =>
  invoke<Pack>("pin_file", { id, path, pinned });
export const openLink = (url: string) => invoke<void>("open_link", { url });
