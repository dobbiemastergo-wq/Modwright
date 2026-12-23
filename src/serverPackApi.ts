import { invoke } from "@tauri-apps/api/core";

export interface ServerPack {
  /** Mods that only players need. */
  left_out: string[];
  /** Mods that are in it, but that nothing says work on a server. */
  unsure: string[];
  /** Files the pack itself is still waiting for. */
  missing: string[];
}

/** Null when the player closes the file picker. */
export const makeServer = (id: string) => invoke<ServerPack | null>("make_server", { id });
/** Shows the last server that was made in its folder. */
export const showServer = () => invoke<void>("show_server");
