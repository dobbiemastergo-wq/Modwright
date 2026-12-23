import { invoke } from "@tauri-apps/api/core";
import { type Loader, type Pack, type PackFile, reporting, type Step } from "./api";

/** What a code would install. */
export interface SharedPack {
  name: string;
  minecraft: string;
  loader: Loader;
  files: (PackFile & { size: number })[];
  /** How many files were taken off Modrinth since the code was made. */
  missing: number;
}

export const sharePack = (id: string) =>
  invoke<{ code: string; left_out: string[] }>("share_pack", { id });
export const readCode = (code: string) => invoke<SharedPack>("read_code", { code });
export const installShared = (code: string, onStep: (step: Step) => void) =>
  invoke<Pack>("install_shared", { code, progress: reporting(onStep) });
