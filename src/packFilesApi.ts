import { invoke } from "@tauri-apps/api/core";
import { type Pack, reporting, type Step } from "./api";

/** Something a pack should have, that only its CurseForge page offers. */
export interface Missing {
  /** Null when the pack file doesn't say. */
  name: string | null;
  page: string;
  folder: string;
}

export interface Collected {
  pack: Pack;
  missing: Missing[];
  added: string[];
}

export type Format = "modrinth" | "curseforge";

/** Null when the player closes the file picker, here and below. */
export const importPack = (onStep: (step: Step) => void) =>
  invoke<{ pack: Pack; missing: Missing[]; note: string | null } | null>("import_pack", {
    progress: reporting(onStep),
  });
/** Resolves to the names of files that couldn't be put in. */
export const exportPack = (id: string, format: Format) =>
  invoke<string[] | null>("export_pack", { id, format });
export const missingFiles = (id: string) => invoke<Missing[]>("missing_files", { id });
export const skipMissing = (id: string, page: string) =>
  invoke<Missing[]>("skip_missing", { id, page });
export const openMissing = (id: string, page: string) => invoke<void>("open_missing", { id, page });
export const collectDownloads = (id: string, since: number, opened: string) =>
  invoke<Collected>("collect_downloads", { id, since, opened });
export const chooseDownload = (id: string, page: string) =>
  invoke<Collected | null>("choose_download", { id, page });
