import { useEffect, useState } from "react";
import type { Pack } from "../api";
import { type Waiting, waitingUpdates } from "./api";

const FRESH = 30 * 60 * 1000;

/** What was found, and when. Kept while other pages are open. */
const known = new Map<string, { waiting: Waiting; at: number }>();

/** Changes when something in the pack does, so an old answer isn't used then. */
const keyOf = (pack: Pack) =>
  [
    pack.id,
    pack.version,
    pack.minecraft,
    pack.loader,
    ...pack.files.map((f) => `${f.path} ${f.version_id} ${f.pinned ?? false}`),
  ].join("\n");

/** Looks which packs have updates, one after the other. By the id of each pack. */
export function useWaiting(packs: Pack[]) {
  const [, setFound] = useState(0);
  useEffect(() => {
    let current = true;
    void (async () => {
      for (const pack of packs) {
        const key = keyOf(pack);
        if (Date.now() - (known.get(key)?.at ?? 0) < FRESH) continue;
        try {
          known.set(key, { waiting: await waitingUpdates(pack.id), at: Date.now() });
        } catch {
          return; // Without internet there is nothing to show, and no reason to go on.
        }
        if (!current) return;
        setFound((n) => n + 1);
      }
    })();
    return () => {
      current = false;
    };
  }, [packs]);
  return (pack: Pack) => known.get(keyOf(pack))?.waiting ?? null;
}
