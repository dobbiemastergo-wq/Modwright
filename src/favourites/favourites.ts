import { useSyncExternalStore } from "react";
import { type Item, listFavourites, setFavourite } from "./api";

/** The player's favourites, the same on every page. */
let all: readonly Item[] = [];
const listeners = new Set<() => void>();

function set(items: readonly Item[]) {
  all = items;
  for (const listener of [...listeners]) listener();
}

export const loadFavourites = async () => set(await listFavourites());
export const changeFavourite = async (item: Item, on: boolean) => set(await setFavourite(item, on));

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** The newest last. */
export const useFavourites = () => useSyncExternalStore(subscribe, () => all);
