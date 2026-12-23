import { invoke } from "@tauri-apps/api/core";
import { type Pack, reporting, type Step } from "../api";
import type { World } from "../history/api";

/** A mod that the player is trying out. */
export interface Trial {
  /** The id of the pack. */
  pack: string;
  project: string;
  path: string;
  title: string;
  icon_url: string | null;
  /** How the last game since it was added went. */
  state: "not_played" | "playing" | "fine" | "crashed" | "unclear";
}

/** What to know before a file is removed. */
export interface Removal {
  /** Paths of what was added for this file and that nothing else needs. */
  extras: string[];
  /** With the paths of the file and extras that each world was played with. */
  worlds: (World & { with: string[] })[];
  /** Paths of the file and extras that put their own things in worlds. */
  adds_things: string[];
}

/** Adds a mod from Modrinth, on trial. */
export const tryMod = (id: string, project: string, onStep: (step: Step) => void) =>
  invoke<{ pack: Pack; also_added: string[]; notes: string[] }>("try_mod", {
    id,
    project,
    progress: reporting(onStep),
  });
/** The mods on trial in all packs. */
export const listTrials = () => invoke<Trial[]>("list_trials");
export const keepMod = (id: string, project: string) => invoke<void>("keep_mod", { id, project });
export const checkRemoval = (id: string, path: string) =>
  invoke<Removal>("check_removal", { id, path });
/** Makes a backup of these worlds first. */
export const removeFiles = (
  id: string,
  paths: string[],
  worlds: string[],
  onStep: (step: Step) => void,
) => invoke<Pack>("remove_files", { id, paths, worlds, progress: reporting(onStep) });
