import { expect, test } from "vitest";
import type { StoredBackup, StoredPack } from "./api";
import { chosenBackups, lastCopies } from "./choosing";

const backup = (id: string, gone_worlds: string[]): StoredBackup => ({
  id,
  gone_worlds,
  world: null,
  created: 1,
  reason: "",
  by_hand: false,
  size: 1,
});
const pack = (name: string, backups: StoredBackup[]): StoredPack => ({
  id: name,
  name,
  size: 1,
  mods: 0,
  worlds: 0,
  backups_size: 1,
  backups,
});

test("warns about worlds that only the chosen backups still have", () => {
  const packs = [
    pack("A", [backup("1", ["Home"]), backup("2", ["home", "Castle"]), backup("3", [])]),
    pack("B", [backup("4", ["Home"])]),
  ];
  expect(lastCopies(packs, new Set(["1", "3"]))).toEqual([]);
  expect(lastCopies(packs, new Set(["2"]))).toEqual([{ pack: "A", world: "Castle" }]);
  expect(lastCopies(packs, new Set(["1", "2", "4"])).map((l) => `${l.pack} ${l.world}`)).toEqual([
    "A home",
    "A Castle",
    "B Home",
  ]);
  expect(chosenBackups(packs, new Set(["3", "4"])).map((c) => c.pack.name)).toEqual(["A", "B"]);
});
