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

export interface ServerStatus {
  /** Null if the server keeps it to itself. */
  players: number | null;
  max_players: number | null;
  /** Some of those who are on it. */
  names: string[];
  version: string | null;
  /** In milliseconds. */
  ping: number;
  icon: string | null;
}

export const listServers = (id: string) => invoke<Server[]>("list_servers", { id });
export const recentServers = () => invoke<RecentServer[]>("recent_servers");
/** Null if the server doesn't answer. */
export const serverStatus = (address: string) =>
  invoke<ServerStatus | null>("server_status", { address });
/** Adds a server, or changes the one with the address `old`. */
export const saveServer = (id: string, old: string | null, name: string, address: string) =>
  invoke<void>("save_server", { id, old, name, address });
export const removeServer = (id: string, address: string) =>
  invoke<void>("remove_server", { id, address });
/** Returns the name of the installation to pick in the official launcher. */
export const joinServer = (id: string, { name, address }: Server, onStep: (step: Step) => void) =>
  invoke<string>("join_server", { id, name, address, progress: reporting(onStep) });
