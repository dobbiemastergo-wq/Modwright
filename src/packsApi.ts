import { invoke } from "@tauri-apps/api/core";
import { type Loader, type Pack, reporting, type SearchPage, type Step } from "./api";

/** A pack in the Modrinth App. */
export interface AppPack {
  folder: string;
  name: string;
  minecraft: string;
  loader: Loader | null;
}

/** `minecraft` is null for any version. */
export const searchModpacks = (text: string, minecraft: string | null, offset: number) =>
  invoke<SearchPage>("search_modpacks", { text, minecraft, offset });
export const installModpack = (
  project: string,
  minecraft: string | null,
  onStep: (step: Step) => void,
) => invoke<Pack>("install_modpack", { project, minecraft, progress: reporting(onStep) });
export const modrinthAppPacks = () => invoke<AppPack[]>("modrinth_app_packs");
export const bringOver = (folder: string, onStep: (step: Step) => void) =>
  invoke<Pack>("bring_over", { folder, progress: reporting(onStep) });
