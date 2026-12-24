import { expect, it } from "vitest";
import type { Pack, PackFile } from "../api";
import { neededBy } from "../contentApi";
import type { Contents } from "./api";
import { arrange, asText, byUse, type Filter, moved, type Sort } from "./arrange";

const file = (path: string, title: string, size: number, more?: Partial<PackFile>): PackFile => ({
  path,
  title,
  size,
  version_number: "1.0",
  project_id: title,
  version_id: title,
  icon_url: null,
  automatic: false,
  dependencies: [],
  ...more,
});
const files = [
  file("mods/s.jar", "Sodium", 5),
  file("mods/a.jar.disabled", "amber", 9, { project_id: null, version_number: null }),
  file("mods/f.jar", "Fabric API", 7, { automatic: true }),
  file("resourcepacks/x.zip", "X", 1),
  file("resourcepacks/y.zip", "Y", 2),
  file("resourcepacks/z.zip", "Z", 3),
];
const pack: Pack = {
  id: "p",
  name: "Mine",
  version: "1",
  minecraft: "1.21.1",
  loader: "fabric",
  loader_version: "0.16.14",
  files,
};
const contents: Contents = {
  in_use: ["resourcepacks/z.zip", "resourcepacks/x.zip"],
  groups: [],
  added: { "mods/f.jar": 20, "mods/s.jar": 10 },
  schematics: null,
};
const titles = (all: PackFile[]) => all.map((f) => f.title).join();
const shown = (filter: Filter, sort: Sort, text = "") =>
  titles(arrange(files, contents, { text, filter, sort }));

it("sorts what is in a pack", () => {
  expect(shown("all", "name")).toBe("amber,Fabric API,Sodium,X,Y,Z");
  expect(shown("all", "added")).toBe("Fabric API,Sodium,amber,X,Y,Z");
  expect(shown("all", "size")).toBe("amber,Fabric API,Sodium,Z,Y,X");
});

it("filters what is in a pack", () => {
  // A resource pack is off when the game doesn't use it.
  expect(shown("off", "name")).toBe("amber,Y");
  expect(shown("needed", "name")).toBe("Fabric API");
  expect(shown("own", "name")).toBe("amber");
  expect(shown("all", "name", "sod")).toBe("Sodium");
});

it("shows resource packs in the order of the game", () => {
  expect(titles(byUse(files.slice(3), contents))).toBe("Z,X,Y");
  expect(moved(["a", "b", "c"], "c", -1)).toEqual(["a", "c", "b"]);
  expect(moved(["a", "b"], "a", -1)).toEqual(["a", "b"]);
});

it("writes the list as text", () => {
  expect(asText(pack, contents)).toBe(
    `Mine
Minecraft 1.21.1, Fabric 0.16.14

Mods (3)
- amber (switched off)
- Fabric API 1.0
- Sodium 1.0

Resource packs (3)
- X 1.0
- Y 1.0 (switched off)
- Z 1.0
`,
  );
});

it("finds what needs any of several files", () => {
  const needs = (project_id: string) => ({
    dependencies: [{ project_id, version_id: null, dependency_type: "required" }],
  });
  const all = [
    files[0],
    files[2],
    file("mods/i.jar", "Iris", 1, needs("Sodium")),
    file("mods/m.jar", "Menu", 1, needs("Fabric API")),
  ];
  const found = neededBy({ ...pack, files: all }, [all[0], all[1], all[2]]);
  expect(titles(found)).toBe("Menu");
});
