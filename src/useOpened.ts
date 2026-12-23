import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";
import { type Opened, takeOpened } from "./desktopApi";

const key = "updating-since";
const FIVE_MINUTES = 5 * 60 * 1000;

/**
 * After an update, Packyard opens again with what it was opened with the first
 * time. That is done already, so it is skipped once.
 */
export const updateStarts = () => localStorage.setItem(key, String(Date.now()));
export const updateFailed = () => localStorage.removeItem(key);

function justUpdated() {
  const since = Number(localStorage.getItem(key));
  localStorage.removeItem(key);
  return Date.now() - since < FIVE_MINUTES;
}

/** Calls back with every shortcut or pack file that Packyard is opened with. */
export function useOpened(onOpened: (opened: Opened) => void) {
  const latest = useRef(onOpened);
  latest.current = onOpened;

  useEffect(() => {
    let skip = justUpdated();
    async function take() {
      const skipThese = skip;
      skip = false;
      const all = await takeOpened();
      if (!skipThese) for (const opened of all) latest.current(opened);
    }
    // Listens first, so that nothing falls in between.
    const listening = listen("opened", () => void take());
    void listening.then(take);
    return () => void listening.then((stop) => stop());
  }, []);
}
