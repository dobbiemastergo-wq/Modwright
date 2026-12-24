import { invoke } from "@tauri-apps/api/core";
import { type Pack, reporting, type SearchPage, type Step } from "../api";
import type { Filter } from "../search/filters";

export interface RecentWorld {
  pack_id: string;
  /** The name of its folder, which is how a pack's worlds are told apart. */
  folder: string;
  name: string;
  /** Seconds since 1970, like every time here. */
  last_played: number;
}

export interface Advancement {
  title: string;
  description: string;
  done: boolean;
  done_at: number | null;
}

export interface WorldDetails {
  /** As text, because it can be larger than what a number here can hold. */
  seed: string | null;
  difficulty: string | null;
  cheats: boolean | null;
  /** The value is `true`, `false` or a number. */
  rules: { name: string; value: string }[];
  /** Those that are done come first. */
  advancements: { name: string; advancements: Advancement[] }[];
}

export interface DataPack {
  file: string;
  title: string;
  version: string | null;
  /** Null if it isn't from Modrinth. */
  project_id: string | null;
  icon_url: string | null;
  on: boolean;
}

export interface Friend {
  uuid: string;
  name: string;
}

export const recentWorlds = () => invoke<RecentWorld[]>("recent_worlds");
/** Returns the name of the installation to pick in the official launcher. */
export const playWorld = (id: string, world: string, onStep: (step: Step) => void) =>
  invoke<string>("play_world", { id, world, progress: reporting(onStep) });
/**
 * Adds e4mc if the pack doesn't have it. `installation` is null if this Minecraft
 * can't go straight to a world, and then the pack itself is selected.
 */
export const playWithFriends = (
  id: string,
  world: string,
  anyone: boolean,
  onStep: (step: Step) => void,
) =>
  invoke<{ pack: Pack; installation: string | null }>("play_with_friends", {
    id,
    world,
    anyone,
    progress: reporting(onStep),
  });

export const worldDetails = (id: string, world: string) =>
  invoke<WorldDetails>("world_details", { id, world });

export const listDataPacks = (id: string, world: string) =>
  invoke<DataPack[]>("list_data_packs", { id, world });
export const searchDataPacks = (text: string, minecraft: string, filter: Filter, offset: number) =>
  invoke<SearchPage>("search_data_packs", { text, minecraft, filter, offset });
export const addDataPack = (
  id: string,
  world: string,
  project: string,
  onStep: (step: Step) => void,
) =>
  invoke<{ also_added: string[]; notes: string[] }>("add_data_pack", {
    id,
    world,
    project,
    progress: reporting(onStep),
  });
export const removeDataPack = (id: string, world: string, file: string, backUp: boolean) =>
  invoke<void>("remove_data_pack", { id, world, file, backUp });

/** One list for every pack. Adding and removing give the new list. */
export const listFriends = () => invoke<Friend[]>("list_friends");
export const addFriend = (name: string) => invoke<Friend[]>("add_friend", { name });
export const removeFriend = (uuid: string) => invoke<Friend[]>("remove_friend", { uuid });
