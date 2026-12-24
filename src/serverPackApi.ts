import { invoke } from "@tauri-apps/api/core";

export interface ServerPack {
  /** Mods that only players need. */
  left_out: string[];
  /** Mods that are in it, but that nothing says work on a server. */
  unsure: string[];
  /** Files the pack itself is still waiting for. */
  missing: string[];
}

/** Null when the player closes the file picker. `host` adds what it takes to run it on this PC. */
export const makeServer = (id: string, extras: string[] | null, host: boolean) =>
  invoke<ServerPack | null>("make_server", { id, extras, host });
/** Shows the last server that was made in its folder. */
export const showServer = () => invoke<void>("show_server");
