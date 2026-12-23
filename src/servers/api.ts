import { invoke } from "@tauri-apps/api/core";
import { reporting, type Step } from "../api";

export interface Server {
  name: string;
  address: string;
  /** A PNG image as Base64. */
  icon: string | null;
  /** Seconds since 1970, or null if it was never played on. */
  last_played: number | null;
}

export interface RecentServer extends Server {
  pack_id: string;
}

export const listServers = (id: string) => invoke<Server[]>("list_servers", { id });
export const recentServers = () => invoke<RecentServer[]>("recent_servers");
/** Returns the name of the installation to pick in the official launcher. */
export const joinServer = (id: string, { name, address }: Server, onStep: (step: Step) => void) =>
  invoke<string>("join_server", { id, name, address, progress: reporting(onStep) });
