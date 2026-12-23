import { invoke } from "@tauri-apps/api/core";
import type { Pack } from "../api";

export interface AddedFiles {
  pack: Pack;
  added: string[];
  /** Why the other files weren't added. */
  refused: string[];
  notes: string[];
}

/** `files` are paths on this PC. */
export const addFiles = (id: string, files: string[]) =>
  invoke<AddedFiles>("add_files", { id, files });
/** Null when the player closes the file picker. */
export const chooseFiles = (id: string) => invoke<AddedFiles | null>("choose_files", { id });
/** Null when nothing was put in the pack's folders by hand. */
export const findByHand = (id: string) =>
  invoke<{ pack: Pack; found: string[] } | null>("find_by_hand", { id });
