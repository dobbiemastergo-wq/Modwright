import type { DependencyMap, Link } from "./api";

export const card = { width: 216, height: 62 };
const gap = { across: 58, down: 16 };
const margin = 6;
/** How much room a line gets that goes past a column. */
const lane = 10;

export interface Place {
  x: number;
  y: number;
}

/** A card in a column, or a line that goes past it. */
interface Item {
  key: string;
  /** What leads to it in the column before. */
  from: string[];
  height: number;
}

/** What it needs, what is optional and what is inside it are on the map. */
export const isDrawn = ({ kind }: Link) => kind !== "incompatible" && kind !== "unknown";

/**
 * Puts the project on the left and everything it leads to in columns to its right, so
 * that lines go to the right.
 */
export function arrange(map: DependencyMap) {
  const all = map.links.filter(isDrawn);
  const leadsTo = (id: string) => all.filter((l) => l.from === id);
  const start = map.projects[0]?.id;

  // Mods can need each other in a circle. A line that goes back doesn't count then.
  const forward: Link[] = [];
  const order: string[] = [];
  const state = new Map<string, "busy" | "done">();
  function visit(id: string) {
    state.set(id, "busy");
    for (const link of leadsTo(id)) {
      if (state.get(link.to) === "busy") continue;
      forward.push(link);
      if (!state.has(link.to)) visit(link.to);
    }
    state.set(id, "done");
    order.unshift(id);
  }
  if (start !== undefined) visit(start);

  // Nearly everything needs a library such as Fabric API. A line to something that is
  // already needed through another one says nothing new, and makes the map hard to read.
  const required = forward.filter((l) => l.kind === "required");
  function reaches(from: string, to: string): boolean {
    return required.some((l) => l.from === from && (l.to === to || reaches(l.to, to)));
  }
  const isDetour = (link: Link) =>
    required.some((l) => l.from === link.from && l.to !== link.to && reaches(l.to, link.to));
  const links = all.filter((l) => !(required.includes(l) && isDetour(l)));

  const column = new Map(order.map((id) => [id, 0]));
  for (const id of order) {
    for (const { to } of forward.filter((l) => l.from === id)) {
      column.set(to, Math.max(column.get(to)!, column.get(id)! + 1));
    }
  }
  // A line past other columns gets a place of its own there, between the cards.
  const columns: Item[][] = [];
  const put = (at: number, item: Item) => (columns[at] ??= []).push(item);
  for (const { id } of map.projects) {
    const at = column.get(id);
    if (at !== undefined) put(at, { key: id, from: [], height: card.height });
  }
  const find = (key: string) => columns.flat().find((item) => item.key === key)!;
  const drawn = links.map((link) => {
    const [first, last] = [column.get(link.from)!, column.get(link.to)!];
    const stops: Item[] = [];
    let before = link.from;
    for (let at = first + 1; at < last; at++) {
      const key = `${link.from} ${link.to} ${at}`;
      const stop = { key, from: [before], height: lane };
      put(at, stop);
      stops.push(stop);
      before = key;
    }
    if (last > first) find(link.to).from.push(before);
    return { link, stops };
  });

  // Next to what leads to it, so that fewer lines cross.
  const middle = new Map<string, number>();
  let height = 0;
  for (const items of columns) {
    const pull = ({ from }: Item) =>
      from.length ? from.reduce((sum, key) => sum + middle.get(key)!, 0) / from.length : 0;
    items.sort((a, b) => pull(a) - pull(b));
    const total = items.reduce((sum, item) => sum + item.height + gap.down, -gap.down);
    let top = -total / 2;
    for (const item of items) {
      middle.set(item.key, top + item.height / 2);
      top += item.height + gap.down;
    }
    height = Math.max(height, total);
  }
  height += 2 * margin;

  const x = (at: number) => margin + at * (card.width + gap.across);
  const y = (key: string) => height / 2 + middle.get(key)!;
  const places = new Map<string, Place>();
  for (const [id, at] of column) places.set(id, { x: x(at), y: y(id) - card.height / 2 });
  const lines = drawn.map(({ link, stops }) => {
    const [from, to] = [places.get(link.from)!, places.get(link.to)!];
    if (to.x <= from.x) return { ...link, path: lineBack(from, to) };
    let [endX, endY] = [from.x + card.width, y(link.from)];
    let path = `M${endX} ${endY}`;
    const curve = (toX: number, toY: number) => {
      const half = (endX + toX) / 2;
      path += `C${half} ${endY} ${half} ${toY} ${toX} ${toY}`;
      [endX, endY] = [toX, toY];
    };
    stops.forEach((stop, i) => {
      const left = x(column.get(link.from)! + 1 + i);
      curve(left, y(stop.key));
      endX = left + card.width;
      path += `H${endX}`;
    });
    curve(to.x, y(link.to));
    return { ...link, path };
  });
  const width = columns.length * (card.width + gap.across) - gap.across + 2 * margin;
  return { places, lines, width, height };
}

/** The line to something further to the left, which goes round below. */
function lineBack(from: Place, to: Place) {
  const [x1, x2] = [from.x + card.width / 2, to.x + card.width / 2];
  const [out, into] = [from.y + card.height, to.y + card.height];
  const low = Math.max(out, into) + 12;
  return `M${x1} ${out}C${x1} ${low} ${x2} ${low} ${x2} ${into}`;
}

/** Everything that comes along by itself with a project, also through each other. */
function broughtBy(map: DependencyMap, start: string) {
  const found = new Set([start]);
  // What is added to a set while it is walked through gets its turn too.
  for (const id of found) {
    for (const link of map.links) {
      if (link.from === id && link.kind === "required") found.add(link.to);
    }
  }
  return found;
}

/** The project the map is about, and what comes along with it. */
export function neededFor(map: DependencyMap) {
  return map.projects.length ? broughtBy(map, map.projects[0].id) : new Set<string>();
}

/** What only comes along with an optional one, by its id, and which one that is. */
export function optionalFor(map: DependencyMap) {
  const needed = neededFor(map);
  const start = map.projects[0]?.id;
  const choices = map.links.filter((l) => l.from === start && l.kind === "optional");
  const found = new Map<string, string>();
  for (const { to: choice } of choices) {
    for (const id of broughtBy(map, choice)) {
      const isChoice = choices.some((l) => l.to === id);
      if (!needed.has(id) && !isChoice && !found.has(id)) found.set(id, choice);
    }
  }
  return found;
}

/**
 * What mods in the pack need and don't have, by its id, and which mod needs it.
 * `works` says whether a project is in the pack and switched on.
 */
export function missingFrom(map: DependencyMap, works: (id: string) => boolean) {
  const found = new Map<string, string>();
  for (const { id: owner } of map.projects.filter((p) => works(p.id))) {
    for (const link of map.links) {
      const isMissing = link.from === owner && link.kind === "required" && !works(link.to);
      if (isMissing && !found.has(link.to)) found.set(link.to, owner);
    }
  }
  // What is missing can need more that isn't there.
  for (const [id, owner] of found) {
    for (const link of map.links) {
      const isMissing = link.from === id && link.kind === "required" && !works(link.to);
      if (isMissing && !found.has(link.to)) found.set(link.to, owner);
    }
  }
  return found;
}
