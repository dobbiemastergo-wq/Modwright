import { expect, test } from "vitest";
import type { Removal } from "./api";
import { list, touched } from "./removal";

test("lists names", () => {
  expect(list([])).toBe("");
  expect(list(["A"])).toBe("A");
  expect(list(["A", "B"])).toBe("A and B");
  expect(list(["A", "B", "C"])).toBe("A, B and C");
});

test("only counts worlds that were played with what is removed", () => {
  const world = (folder: string, paths: string[]) => ({ folder, with: paths });
  const removal = {
    dependents: [],
    extras: ["create"],
    worlds: [world("Home", ["addon", "create"]), world("Old", ["create"])],
    adds_things: ["create"],
  } as unknown as Removal;
  const names = (paths: string[]) => touched(removal, paths).worlds.map((w) => w.folder);
  expect(names(["addon", "create"])).toEqual(["Home", "Old"]);
  expect(touched(removal, ["addon", "create"]).loses).toBe(true);
  expect(names(["addon"])).toEqual(["Home"]);
  expect(touched(removal, ["addon"]).loses).toBe(false);
});
