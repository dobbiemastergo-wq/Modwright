import { invoke } from "@tauri-apps/api/core";
import type { Screenshot } from "../history/api";

export interface StoredBackup {
  id: string;
  /** The world this is a backup of, or null for the whole pack. */
  world: string | null;
  /** Seconds since 1970. */
  created: number;
  reason: string;
  by_hand: boolean;
  /** In bytes, like every size here. */
  size: number;
  /** Worlds in it that the pack doesn't have any more. */
  gone_worlds: string[];
}

export interface StoredPack {
  id: string;
  name: string;
  size: number;
  mods: number;
  worlds: number;
  backups_size: number;
  /** Newest first. */
  backups: StoredBackup[];
}

/** A mod loader in the official launcher's folder. */
export interface UnusedVersion {
  id: string;
  size: number;
}

export interface PackScreenshot extends Screenshot {
  /** The id of the pack it was taken in. */
  pack: string;
}

export const storage = () => invoke<StoredPack[]>("storage");
export const packStorage = (id: string) => invoke<StoredPack>("pack_storage", { id });
export const deleteBackups = (id: string, backups: string[]) =>
  invoke<void>("delete_backups", { id, backups });
export const unusedVersions = () => invoke<UnusedVersion[]>("unused_versions");
export const deleteVersions = (ids: string[]) => invoke<void>("delete_versions", { ids });
export const allScreenshots = () => invoke<PackScreenshot[]>("all_screenshots");
