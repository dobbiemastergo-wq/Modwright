import { invoke } from "@tauri-apps/api/core";
import { reporting, type Step } from "../api";

export interface PacksFolder {
  folder: string;
  /** It is the folder that Packyard uses when nothing else was chosen. */
  usual: boolean;
  /** It isn't there now, such as when its drive isn't connected. */
  away: boolean;
}

export interface NewPlace {
  folder: string;
  /** How many packs are in there already. Then those are used, and nothing moves. */
  packs: number;
}

export const packsFolder = () => invoke<PacksFolder>("packs_folder");
/** Null when the player closed the folder picker. */
export const choosePacksFolder = () => invoke<NewPlace | null>("choose_packs_folder");
export const usualPacksFolder = () => invoke<NewPlace>("usual_packs_folder");
export const movePacks = (folder: string, onStep: (step: Step) => void) =>
  invoke<void>("move_packs", { folder, progress: reporting(onStep) });
