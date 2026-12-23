import { Channel, invoke } from "@tauri-apps/api/core";

export type Loader = "fabric" | "neoforge" | "forge" | "quilt";

export const loaderNames: Record<Loader, string> = {
  fabric: "Fabric",
  neoforge: "NeoForge",
  forge: "Forge",
  quilt: "Quilt",
};

export interface Dependency {
  project_id: string | null;
  version_id: string | null;
  dependency_type: string;
}

export interface PackFile {
  path: string;
  title: string;
  version_number: string | null;
  project_id: string | null;
  version_id: string | null;
  icon_url: string | null;
  automatic: boolean;
  dependencies: Dependency[];
}

export interface Pack {
  id: string;
  name: string;
  version: string;
  minecraft: string;
  loader: Loader;
  loader_version: string;
  files: PackFile[];
}

export interface SearchHit {
  project_id: string;
  title: string;
  description: string;
  author: string;
  downloads: number;
  icon_url: string | null;
}

export interface SearchPage {
  hits: SearchHit[];
  offset: number;
  total_hits: number;
}

export interface Step {
  done: number;
  total: number;
}

export function reporting(onStep: (step: Step) => void) {
  const channel = new Channel<Step>();
  channel.onmessage = onStep;
  return channel;
}

export const listPacks = () => invoke<{ packs: Pack[]; unreadable: string[] }>("list_packs");
export const minecraftVersions = () => invoke<string[]>("minecraft_versions");
export const createPack = (name: string, minecraft: string, loader: Loader) =>
  invoke<Pack>("create_pack", { name, minecraft, loader });
export const deletePack = (id: string) => invoke<void>("delete_pack", { id });
export const play = (id: string) => invoke<void>("play", { id });
/** Whether the official launcher is in the way of playing, and may be closed. */
export const canCloseLauncher = () => invoke<boolean>("can_close_launcher");
export const closeLauncher = () => invoke<void>("close_launcher");
/** Ids of the packs whose game is running. */
export const playing = () => invoke<string[]>("playing");
export const stop = (id: string) => invoke<void>("stop", { id });
export const searchMods = (
  text: string,
  pack: Pick<Pack, "minecraft" | "loader">,
  offset: number,
) =>
  invoke<SearchPage>("search_mods", {
    text,
    minecraft: pack.minecraft,
    loader: pack.loader,
    offset,
  });
export const addMod = (id: string, project: string, onStep: (step: Step) => void) =>
  invoke<{ pack: Pack; also_added: string[]; notes: string[] }>("add_mod", {
    id,
    project,
    progress: reporting(onStep),
  });
export const removeFile = (id: string, path: string) => invoke<Pack>("remove_file", { id, path });
/** Looks for a newer Modwright and downloads it. */
export const findAppUpdate = () =>
  invoke<{ version: string; notes: string | null } | null>("find_app_update");
/** Closes Modwright and opens the new version. Only returns if that failed. */
export const installAppUpdate = () => invoke<void>("install_app_update");
