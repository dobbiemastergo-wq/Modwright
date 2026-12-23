import { invoke } from "@tauri-apps/api/core";
import { type Loader, reporting, type Step } from "./api";
import type { Imported } from "./packFilesApi";

/** What the player opened Packyard with. */
export type Opened = { kind: "play"; id: string } | { kind: "file"; path: string };

export interface Preview {
  name: string;
  version: string;
  minecraft: string;
  loader: Loader;
  mods: string[];
  /** In bytes. */
  size: number;
}

export const takeOpened = () => invoke<Opened[]>("take_opened");
export const previewOpened = (path: string) => invoke<Preview>("preview_opened", { path });
export const importOpened = (path: string, onStep: (step: Step) => void) =>
  invoke<Imported>("import_opened", {
    path,
    progress: reporting(onStep),
  });

export const hasShortcut = (id: string) => invoke<boolean>("has_shortcut", { id });
export const addShortcut = (id: string) => invoke<void>("add_shortcut", { id });
export const removeShortcut = (id: string) => invoke<void>("remove_shortcut", { id });

export const opensPackFiles = () => invoke<boolean>("opens_pack_files");
/** False if the player has to choose it in the Windows settings, which then open. */
export const openPackFiles = () => invoke<boolean>("open_pack_files");
