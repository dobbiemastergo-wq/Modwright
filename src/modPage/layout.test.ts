import { expect, it } from "vitest";
import type { DependencyMap } from "./api";
import { arrange, card, missingFrom, neededFor, optionalFor } from "./layout";

type Kind = DependencyMap["links"][number]["kind"];

function mapOf(links: [string, string, Kind?][]): DependencyMap {
  const ids = [...new Set(links.flatMap(([from, to]) => [from, to]))];
  return {
    projects: ids.map((id) => ({
      id,
      title: id,
      icon_url: null,
      kind: "mod",
      available: true,
      has_page: true,
    })),
    links: links.map(([from, to, kind = "required"]) => ({ from, to, kind })),
    elsewhere: [],
  };
}

it("puts everything to the right of what needs it", () => {
  const { places, lines } = arrange(
    mapOf([
      ["a", "b"],
      ["a", "api"],
      ["b", "c"],
      ["c", "api"],
      ["a", "menu", "optional"],
      ["a", "bad", "incompatible"],
      ["a", "in", "embedded"],
    ]),
  );
  const x = (id: string) => places.get(id)!.x;
  expect(x("a")).toBeLessThan(x("b"));
  expect(x("b")).toBeLessThan(x("c"));
  expect(x("c")).toBeLessThan(x("api"));
  expect(x("menu")).toBe(x("b"));
  expect(lines.map((l) => `${l.from}${l.to}`)).toEqual(["ab", "bc", "capi", "amenu", "ain"]);
  expect(x("in")).toBe(x("b"));
  expect(places.has("bad")).toBe(false);
});

it("never puts two on top of each other, also when they go round in circles", () => {
  const map = mapOf([
    ["a", "b"],
    ["b", "c"],
    ["c", "a"],
    ["c", "b"],
    ["a", "d"],
    ["a", "e"],
    ["d", "f"],
    ["e", "f"],
  ]);
  const { places, width, height } = arrange(map);
  const all = [...places.values()];
  expect(all).toHaveLength(6);
  for (const [i, p] of all.entries()) {
    expect(p.x >= 0 && p.y >= 0).toBe(true);
    expect(p.x + card.width <= width && p.y + card.height <= height).toBe(true);
    for (const q of all.slice(i + 1)) {
      expect(p.x !== q.x || Math.abs(p.y - q.y) >= card.height).toBe(true);
    }
  }
});

it("tells what comes along from what only optional ones need", () => {
  const map = mapOf([
    ["a", "b"],
    ["b", "c"],
    ["a", "d", "optional"],
    ["d", "e"],
    ["c", "a"],
  ]);
  expect([...neededFor(map)].sort()).toEqual(["a", "b", "c"]);
});

it("names the optional one that brings something along", () => {
  const map = mapOf([
    ["end", "lib"],
    ["lib", "api"],
    ["end", "menu", "optional"],
    ["end", "emi", "optional"],
    ["menu", "text"],
    ["menu", "api"],
    ["text", "deep"],
    ["emi", "menu"],
  ]);
  expect([...optionalFor(map)]).toEqual([
    ["text", "menu"],
    ["deep", "menu"],
  ]);
});

it("finds what mods in the pack miss, also behind an optional one", () => {
  const map = mapOf([
    ["end", "lib"],
    ["end", "menu", "optional"],
    ["menu", "text"],
    ["menu", "api"],
    ["text", "deep"],
  ]);
  const missing = (...here: string[]) => [...missingFrom(map, (id) => here.includes(id))];
  expect(missing("menu", "api")).toEqual([
    ["text", "menu"],
    ["deep", "menu"],
  ]);
  expect(missing("end", "lib")).toEqual([]);
  expect(missing("end")).toEqual([["lib", "end"]]);
  expect(missing()).toEqual([]);
});

it("doesn't count what is inside a mod as something to add", () => {
  const map = mapOf([
    ["a", "b"],
    ["b", "in", "embedded"],
  ]);
  expect([...neededFor(map)]).toEqual(["a", "b"]);
  expect(optionalFor(map).size).toBe(0);
  expect(missingFrom(map, (id) => id !== "in").size).toBe(0);
});
