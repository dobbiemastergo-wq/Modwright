import { expect, it } from "vitest";
import { categories } from "./filters";

it("needs all categories but any of the resolutions", () => {
  expect(categories("resourcepack", new Set(["32x", "themed", "16x", "gui"]))).toEqual([
    ["themed"],
    ["gui"],
    ["16x", "32x"],
  ]);
  expect(categories("mod", new Set())).toEqual([]);
});
