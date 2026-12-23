import type { Removal } from "./api";

/** `A`, `A and B` or `A, B and C`. */
export const list = (names: string[]) =>
  names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;

/** The worlds that notice when these files go, and whether they lose things. */
export function touched(removal: Removal, paths: string[]) {
  const worlds = removal.worlds.filter((w) => w.with.some((path) => paths.includes(path)));
  const loses = worlds.some((w) => w.with.some((p) => paths.includes(p) && removal.adds_things.includes(p)));
  return { worlds, loses };
}
