import { expect, test } from "vitest";
import type { Search } from "./api";
import { explanation, headline } from "./words";

const mod = (title: string) => ({ title, icon_url: null });
const search = (some: Partial<Search>): Search => ({
  step: "halve",
  played: 0,
  left: 1,
  total: 8,
  possible: 1,
  off: [],
  found: [],
  one_of: [],
  dependents: [],
  sure: false,
  world: null,
  ready: true,
  ending: false,
  switch_off: false,
  ...some,
});

test("says what is off and how long it still takes", () => {
  const now = search({ off: [mod("A")], possible: 4, left: 3 });
  expect(headline(now)).toBe("1 mod of 8 off for now");
  expect(explanation(now)).toBe("4 mods could still be the cause. About 3 more tries.");
});

test("is only sure when the problem was gone", () => {
  const found = { step: "found", found: [mod("A")] } as const;
  expect(headline(search({ ...found, found: [mod("A")], sure: true }))).toBe("A breaks this pack");
  expect(headline(search({ ...found, found: [mod("A"), mod("B")] }))).toBe("It's probably A and B");
  expect(headline(search({ step: "found", one_of: [mod("A")] }))).toBe(
    "One of these mods is to blame",
  );
});
