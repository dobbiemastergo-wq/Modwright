import { invoke } from "@tauri-apps/api/core";
import { type Loader, reporting, type Step } from "./api";
import type { Found } from "./modPage/api";
import type { Imported } from "./packFilesApi";

/** What the player opened Packyard with. */
export type Opened =
  | { kind: "play"; id: string; world: string | null }
  | { kind: "file"; path: string }
  | { kind: "link"; link: InstallLink };

/** What the button to install something on Modrinth's website asks for. */
export type InstallLink = { project: string } | { version: string };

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
/** Null if Packyard has no page for it. */
export const followInstallLink = (link: InstallLink) =>
  invoke<Found | null>("follow_install_link", { link });
export const previewOpened = (path: string) => invoke<Preview>("preview_opened", { path });
export const importOpened = (path: string, onStep: (step: Step) => void) =>
  invoke<Imported>("import_opened", {
    path,
    progress: reporting(onStep),
  });

/** These are about the pack, or about one world in it. */
export const hasShortcut = (id: string, world: string | null = null) =>
  invoke<boolean>("has_shortcut", { id, world });
export const addShortcut = (id: string, world: string | null = null) =>
  invoke<void>("add_shortcut", { id, world });
export const removeShortcut = (id: string, world: string | null = null) =>
  invoke<void>("remove_shortcut", { id, world });

export const opensPackFiles = () => invoke<boolean>("opens_pack_files");
/** False if the player has to choose it in the Windows settings, which then open. */
export const openPackFiles = () => invoke<boolean>("open_pack_files");

/** Whether the install buttons on Modrinth's website open Packyard. */
export const opensLinks = () => invoke<boolean>("opens_links");
/** False if the player has to choose it in the Windows settings, which then open. */
export const openLinks = () => invoke<boolean>("open_links");
