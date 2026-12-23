import { invoke } from "@tauri-apps/api/core";

/** `minecraft` is the game as the official launcher starts it by itself. */
export type StartFrom = "latest" | "minecraft" | "nothing" | { pack: string };

export interface NewPackSettings {
  from: StartFrom;
  servers: boolean;
}

/** How copying to one pack went. */
export interface SettingsCopy {
  name: string;
  /** False when that Minecraft has other names for keys. */
  keys: boolean;
  error: string | null;
}

export const newPackSettings = () => invoke<NewPackSettings>("new_pack_settings");
export const saveNewPackSettings = (settings: NewPackSettings) =>
  invoke<void>("save_new_pack_settings", { settings });
export const copyGameSettings = (id: string, to: string[], servers: boolean) =>
  invoke<SettingsCopy[]>("copy_game_settings", { id, to, servers });
export const canUndoGameSettings = (id: string) =>
  invoke<boolean>("can_undo_game_settings", { id });
export const undoGameSettings = (id: string) => invoke<void>("undo_game_settings", { id });
