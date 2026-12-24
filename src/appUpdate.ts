import { useSyncExternalStore } from "react";
import * as api from "./api";

/** Shared by the button at the top of the app and the one in the settings. */
interface State {
  found: api.NewVersion | null;
  /** The window that offers to install it is open. */
  asking: boolean;
}

let state: State = { found: null, asking: false };
const listeners = new Set<() => void>();

function set(change: Partial<State>) {
  state = { ...state, ...change };
  for (const listener of [...listeners]) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export const useAppUpdate = () => useSyncExternalStore(subscribe, () => state);
export const askToUpdate = (asking: boolean) => set({ asking });

let looking: Promise<api.NewVersion | null> | null = null;

/** Looks for a newer Packyard and gets it ready. Two at once would download it twice. */
export function findUpdate() {
  looking ??= api
    .findAppUpdate()
    .then((found) => {
      if (found) set({ found });
      return found;
    })
    .finally(() => {
      looking = null;
    });
  return looking;
}
