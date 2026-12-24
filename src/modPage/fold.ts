import type { DependencyMap, Link, Related } from "./api";
import { isDrawn, neededFor } from "./layout";

/** Many mods that lead nowhere else, shown as one card. */
export interface Group {
  id: string;
  /** The mod that needs them, can use them or has them inside it. */
  owner: string;
  kind: Link["kind"];
  members: Related[];
}

/** A map with more cards than this is hard to take in at once. */
const manyCards = 14;
const smallestGroup = 4;

/**
 * Makes a large map smaller: mods that only lead to one place become one card. What
 * is behind an optional one goes in with it. `keep` has ids that must stay in sight.
 */
export function fold(map: DependencyMap, keep: (id: string) => boolean) {
  const drawn = map.links.filter(isDrawn);
  const start = map.projects[0]?.id;
  const cards = new Set(drawn.flatMap((l) => [l.from, l.to]));
  if (cards.size <= manyCards) return { map, groups: [] };

  const needed = neededFor(map);
  const byId = new Map(map.projects.map((p) => [p.id, p]));
  // It is enough to see one mod that something is inside of. The last is the nearest.
  const holders = new Map(
    drawn.filter((l) => l.kind === "embedded").map((l) => [l.to, l]),
  );
  let links = drawn.filter((l) => l.kind !== "embedded" || holders.get(l.to) === l);

  const groups: Group[] = [];
  for (const owner of cards) {
    for (const kind of ["optional", "required", "embedded"] as const) {
      const isOnlyHere = (id: string) =>
        links.every((l) => l.to !== id || (l.from === owner && l.kind === kind));
      const leadsOn = (id: string) => links.some((l) => l.from === id);
      const isMember = ({ from, to, kind: own }: Link) => {
        if (from !== owner || own !== kind || to === start || keep(to)) return false;
        // Another optional one can need this one too, and then both go in.
        const isElsewhere = links.some((l) => l.to === to && l.from !== owner && needed.has(l.from));
        if (kind === "optional") return !needed.has(to) && !isElsewhere;
        return isOnlyHere(to) && !leadsOn(to);
      };
      const ids = links.filter(isMember).map((l) => l.to);
      if (ids.length < smallestGroup) continue;

      const hidden = new Set(ids);
      // What only these lead to goes in with them. This repeats, as that can lead on.
      for (let before = 0; before !== hidden.size; ) {
        before = hidden.size;
        for (const { from, to } of links) {
          const goesIn = hidden.has(from) && !needed.has(to) && !keep(to);
          if (goesIn && links.every((l) => l.to !== to || hidden.has(l.from))) hidden.add(to);
        }
      }
      const id = `group:${owner}:${kind}`;
      groups.push({ id, owner, kind, members: ids.map((member) => byId.get(member)!) });
      // Lines from the group to what is added anyway would say nothing new.
      const out = links.filter((l) => hidden.has(l.from) && !hidden.has(l.to) && !needed.has(l.to));
      links = links.filter((l) => !hidden.has(l.from) && !hidden.has(l.to));
      links.push({ from: owner, to: id, kind });
      for (const to of new Set(out.map((l) => l.to))) links.push({ from: id, to, kind: "optional" });
    }
  }
  const left = new Set(links.flatMap((l) => [l.from, l.to]));
  const projects = map.projects.filter((p) => p.id === start || left.has(p.id));
  projects.push(
    ...groups.map(({ id }) => ({
      id,
      title: "",
      icon_url: null,
      kind: null,
      available: true,
      has_page: false,
    })),
  );
  return { map: { ...map, projects, links }, groups };
}
