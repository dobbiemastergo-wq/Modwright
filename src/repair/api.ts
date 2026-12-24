import { invoke } from "@tauri-apps/api/core";
import { type Pack, reporting, type Step } from "../api";

/** A file of a pack that isn't as it should be. */
export interface Broken {
  path: string;
  title: string;
  icon_url: string | null;
  problem: "missing" | "damaged";
  /** Why it couldn't be put right. Null if the player has to give the file again. */
  why: string | null;
}

export interface Repaired {
  pack: Pack;
  /** How many files were looked at. */
  checked: number;
  repaired: Broken[];
  left: Broken[];
}

/** Looks at every file, and downloads the ones that are damaged or gone. */
export const repairPack = (id: string, onStep: (step: Step) => void) =>
  invoke<Repaired>("repair_pack", { id, progress: reporting(onStep) });
/** Null when the player closes the file picker. */
export const replaceFile = (id: string, path: string) =>
  invoke<Pack | null>("replace_file", { id, path });
