import { invoke } from "@tauri-apps/api/core";
import type { Pack } from "../api";

export type Answer = "happens" | "fine" | "other";

export interface SearchedMod {
  title: string;
  icon_url: string | null;
}

export interface Search {
  step: "halve" | "without" | "no_mods" | "found" | "not_a_mod";
  /** Tries that were played, and about how many are left. */
  played: number;
  left: number;
  total: number;
  /** How many mods can still be the cause. */
  possible: number;
  off: SearchedMod[];
  found: SearchedMod[];
  /** Mods of which one is to blame too, when it can't be told which. */
  one_of: SearchedMod[];
  /** Mods that don't work without the ones that were found. */
  dependents: SearchedMod[];
  /** The problem was seen to be gone without the mods that were found. */
  sure: boolean;
  /** The world that a copy is made of. */
  world: string | null;
  /** False when preparing the next try was cut short. */
  ready: boolean;
  /** Putting everything back was cut short. */
  ending: boolean;
  /** The player chose to switch off what was found. */
  switch_off: boolean;
}

export const currentSearch = (id: string) => invoke<Search | null>("current_search", { id });
export const startSearch = (id: string, world: string | null) =>
  invoke<Search>("start_search", { id, world });
export const answerSearch = (id: string, answer: Answer) =>
  invoke<Search>("answer_search", { id, answer });
export const undoAnswer = (id: string) => invoke<Search>("undo_answer", { id });
export const resumeSearch = (id: string) => invoke<Search>("resume_search", { id });
/** Puts everything back, and then switches off what was found if asked. */
export const endSearch = (id: string, switchOff: boolean) =>
  invoke<Pack>("end_search", { id, switchOff });
