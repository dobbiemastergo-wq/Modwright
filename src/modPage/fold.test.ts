import { expect, it } from "vitest";
import type { DependencyMap, Link } from "./api";
import { fold } from "./fold";

type Row = [string, string, Link["kind"]?];

function mapOf(links: Row[]): DependencyMap {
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

const many = (count: number, name: string, kind: Link["kind"]) =>
  Array.from({ length: count }, (_, i): Row => ["a", `${name}${i}`, kind]);
const nothing = () => false;
const shown = (map: DependencyMap) => map.links.map((l) => `${l.from} ${l.to}`).sort();

it("leaves a small map as it is", () => {
  const map = mapOf(many(13, "x", "optional"));
  expect(fold(map, nothing)).toEqual({ map, groups: [] });
});

it("makes one card of what leads nowhere else", () => {
  const map = mapOf([
    ...many(10, "x", "required"),
    ...many(6, "in", "embedded"),
    ["a", "b"],
    ["b", "api"],
    ["x9", "api"],
  ]);
  const { map: smaller, groups } = fold(map, (id) => id === "x0");
  expect(groups.map((g) => [g.id, g.members.length])).toEqual([
    ["group:a:required", 8],
    ["group:a:embedded", 6],
  ]);
  expect(shown(smaller)).toEqual([
    "a b",
    "a group:a:embedded",
    "a group:a:required",
    "a x0",
    "a x9",
    "b api",
    "x9 api",
  ]);
});

it("takes along what only optional ones need", () => {
  const map = mapOf([
    ...many(14, "x", "optional"),
    ["a", "b"],
    ["b", "api"],
    ["x1", "lib"],
    ["x2", "lib"],
    ["lib", "deep"],
    ["x3", "api"],
    ["x4", "x5"],
    ["x5", "b"],
  ]);
  const { map: smaller, groups } = fold(map, nothing);
  expect(groups.map((g) => g.members.length)).toEqual([14]);
  expect(shown(smaller)).toEqual(["a b", "a group:a:optional", "b api"]);
});
