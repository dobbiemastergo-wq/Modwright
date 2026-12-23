import type { StoredPack } from "./api";

/** Every chosen backup, with its pack. */
export function chosenBackups(packs: StoredPack[], chosen: ReadonlySet<string>) {
  return packs.flatMap((pack) =>
    pack.backups.filter((b) => chosen.has(b.id)).map((backup) => ({ pack, backup })),
  );
}

/** Worlds that exist nowhere any more once the chosen backups are gone. */
export function lastCopies(packs: StoredPack[], chosen: ReadonlySet<string>) {
  return packs.flatMap((pack) => {
    const worlds = (keep: boolean) =>
      pack.backups
        .filter((b) => chosen.has(b.id) !== keep)
        .flatMap((b) => b.gone_worlds);
    const kept = new Set(worlds(true).map((w) => w.toLowerCase()));
    const lost = worlds(false).filter((w) => !kept.has(w.toLowerCase()));
    const names = new Map(lost.map((w) => [w.toLowerCase(), w]));
    return [...names.values()].map((world) => ({ pack: pack.name, world }));
  });
}
