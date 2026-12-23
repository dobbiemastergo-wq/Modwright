import { invoke } from "@tauri-apps/api/core";
import { type Pack, reporting, type Step } from "./api";

export interface Faster {
  suggestions: {
    key: string;
    title: string;
    icon_url: string | null;
    about: string;
    also_adds: string[];
  }[];
  /** Titles of mods in the pack that already make it faster. */
  have: string[];
  /** Mods that clash with something in the pack. */
  left_out: { title: string; reason: string }[];
}

/** Downloads the mods to check them, but doesn't change the pack. */
export const fasterMods = (id: string, onStep: (step: Step) => void) =>
  invoke<Faster>("faster_mods", { id, progress: reporting(onStep) });
/** Makes a backup and adds some of the mods that were just suggested. */
export const addFasterMods = (id: string, keys: string[], onStep: (step: Step) => void) =>
  invoke<{ pack: Pack }>("add_faster_mods", { id, keys, progress: reporting(onStep) });
