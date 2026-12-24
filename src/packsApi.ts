import { invoke } from "@tauri-apps/api/core";
import { type Loader, type Pack, reporting, type SearchPage, type Step } from "./api";
import type { Filter } from "./search/filters";

/** The launchers that packs can be copied from. */
export const otherApps = {
  modrinth: "Modrinth App",
  curseforge: "CurseForge",
  prism: "Prism Launcher",
  multimc: "MultiMC",
  atlauncher: "ATLauncher",
  gdlauncher: "GDLauncher",
};
export type OtherApp = keyof typeof otherApps;

/** A pack in another launcher. */
export interface AppPack {
  app: OtherApp;
  folder: string;
  name: string;
  minecraft: string;
  loader: Loader | null;
}

/** `minecraft` is null for any version. */
export const searchModpacks = (
  text: string,
  minecraft: string | null,
  filter: Filter,
  offset: number,
) => invoke<SearchPage>("search_modpacks", { text, minecraft, filter, offset });
export const installModpack = (
  project: string,
  minecraft: string | null,
  /** The id of the one to install. Without it, that is the newest release. */
  version: string | null,
  onStep: (step: Step) => void,
) => invoke<Pack>("install_modpack", { project, minecraft, version, progress: reporting(onStep) });
export const otherPacks = () => invoke<AppPack[]>("other_packs");
export const bringOver = ({ app, folder }: AppPack, onStep: (step: Step) => void) =>
  invoke<Pack>("bring_over", { from: app, folder, progress: reporting(onStep) });
