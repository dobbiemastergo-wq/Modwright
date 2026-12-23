import { type ReactElement, useMemo } from "react";
import type { Look, Plant, Sky } from "./looks";

// The scene is measured in blocks. Every size crops this one picture around its
// bottom centre, so a pack looks the same on its card and on its own page.
const width = 48;
const height = 14;
const middle = 26;

type Random = () => number;

function hash(text: string) {
  let state = 0;
  for (const c of text) state = (Math.imul(state, 31) + c.charCodeAt(0)) >>> 0;
  return state;
}

/** Random numbers that are always the same for the same text. */
function randomFrom(text: string): Random {
  let state = hash(text);
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

/**
 * The look of a pack that nobody chose one for. Every look gets a score and the
 * highest wins, so adding looks later changes only the packs that get a new one.
 */
export function automaticLook(looks: Look[], id: string) {
  const score = (look: Look) => randomFrom(`${id} ${look.id}`)();
  return looks.reduce((best, look) => (score(look) > score(best) ? look : best));
}

/** Heights, one per column, that stay within `spread` of `level`. */
function hills(random: Random, level: number, spread: number, steps = 1, change = 0.55) {
  let now = level;
  return Array.from({ length: width }, () => {
    if (random() < change) now += random() < 0.5 ? -steps : steps;
    now = Math.min(level + spread, Math.max(level - spread, now));
    return now;
  });
}

/** Peaks that go up and down steadily. */
function mountains(random: Random, low: number, high: number) {
  let up = random() < 0.5;
  let now = low + Math.floor(random() * (high - low));
  return Array.from({ length: width }, () => {
    if (now >= high || (up && random() < 0.12)) up = false;
    else if (now <= low) up = true;
    if (random() < 0.85) now += up ? 1 : -1;
    return now;
  });
}

function volcano(random: Random) {
  return hills(random, 5, 1).map((level, x) =>
    Math.max(level, Math.min(10, 14 - Math.abs(x - middle))),
  );
}

function outline(levels: number[], lower = 0) {
  const steps = levels.map((level, x) => `V${height - level + lower}H${x + 1}`).join("");
  return `M-1 ${height + 1}V${height - levels[0] + lower}H0${steps}H${width + 1}V${height + 1}Z`;
}

function ceiling(levels: number[]) {
  const steps = levels.map((level, x) => `V${level}H${x + 1}`).join("");
  return `M-1 -1V${levels[0]}H0${steps}H${width + 1}V-1Z`;
}

/** Collects blocks. `top` counts up from the bottom of the picture. */
class Blocks {
  readonly all: ReactElement[] = [];
  add(x: number, top: number, w: number, h: number, fill: string, opacity?: number) {
    this.all.push(
      <rect
        key={this.all.length}
        x={x}
        y={height - top}
        width={w}
        height={h}
        rx={Math.min(0.22, w / 3, h / 3)}
        fill={fill}
        opacity={opacity}
      />,
    );
  }
  path(d: string, stroke: string, strokeWidth: number) {
    this.all.push(
      <path key={this.all.length} d={d} fill="none" stroke={stroke} strokeWidth={strokeWidth} />,
    );
  }
}

/** Draws one plant or building that stands in column `x` on `ground`. */
const plants: Record<
  Plant,
  (b: Blocks, x: number, ground: number, look: Look, random: Random) => void
> = {
  tree(b, x, g, look) {
    const leaves = look.crust ?? look.accent;
    b.add(x + 0.3, g + 2, 0.4, 2.2, look.near);
    b.add(x - 1, g + 3.6, 3, 1.6, leaves);
    b.add(x - 0.5, g + 4.5, 2, 1.3, leaves);
  },
  autumn(b, x, g, look, random) {
    const [leaves, top] = random() < 0.5 ? [look.accent, look.glow] : [look.glow, look.accent];
    b.add(x + 0.3, g + 2, 0.4, 2.2, look.near);
    b.add(x - 1, g + 3.6, 3, 1.6, leaves);
    b.add(x - 0.5, g + 4.5, 2, 1.3, leaves);
    b.add(x - 0.6, g + 3.3, 0.6, 0.6, top);
    b.add(x + 0.7, g + 4.1, 0.6, 0.6, top);
  },
  pine(b, x, g, look) {
    b.add(x + 0.3, g + 1, 0.4, 1.2, look.near);
    b.add(x - 1, g + 1.7, 3, 1, look.near);
    b.add(x - 0.5, g + 2.8, 2, 1.4, look.near);
    b.add(x, g + 3.8, 1, 1.4, look.near);
  },
  festive(b, x, g, look, random) {
    plants.pine(b, x, g, look, random);
    b.add(x + 0.2, g + 4.3, 0.6, 0.6, look.glow);
    b.add(x - 0.7, g + 1.4, 0.4, 0.4, look.accent);
    b.add(x + 1.2, g + 1.4, 0.4, 0.4, look.glow);
    b.add(x + 0.3, g + 1.5, 0.4, 0.4, look.sun);
    b.add(x - 0.1, g + 2.5, 0.4, 0.4, look.glow);
    b.add(x + 0.8, g + 2.6, 0.4, 0.4, look.accent);
  },
  bare(b, x, g, look) {
    b.add(x + 0.2, g + 3.6, 0.5, 4, look.near);
    b.add(x - 0.9, g + 2.6, 1.4, 0.4, look.near);
    b.add(x - 0.9, g + 3.4, 0.4, 1.1, look.near);
    b.add(x + 0.4, g + 3.2, 1.5, 0.4, look.near);
    b.add(x + 1.5, g + 4.1, 0.4, 1.2, look.near);
  },
  palm(b, x, g, look, random) {
    const h = random() * 1.5;
    b.add(x, g + 2 + h, 0.5, 2.4 + h, look.glow);
    b.add(x + 0.3, g + 3.8 + h, 0.5, 2.1, look.glow);
    b.add(x - 1.3, g + 4.5 + h, 1.9, 0.6, look.accent);
    b.add(x - 1.9, g + 4.1 + h, 0.8, 0.9, look.accent);
    b.add(x + 0.6, g + 4.5 + h, 1.9, 0.6, look.accent);
    b.add(x + 2.1, g + 4.1 + h, 0.8, 0.9, look.accent);
    b.add(x - 0.1, g + 4.9 + h, 1.3, 0.7, look.accent);
  },
  jungle(b, x, g, look, random) {
    const h = Math.floor(random() * 3);
    b.add(x, g + 4 + h, 0.7, 4.4 + h, look.near);
    b.add(x - 1.6, g + 5 + h, 4, 1.4, look.accent);
    b.add(x - 0.9, g + 5.9 + h, 2.6, 1.2, look.accent);
    b.add(x - 1.2, g + 3.8 + h, 0.25, 1.8, look.accent);
    b.add(x + 1.7, g + 3.8 + h, 0.25, 1.1, look.accent);
    if (random() < 0.5) b.add(x + 0.9, g + 4.3 + h, 0.5, 0.5, look.glow);
  },
  bamboo(b, x, g, look, random) {
    const h = random() * 4;
    const fill = random() < 0.4 ? look.near : look.accent;
    b.add(x + 0.3, g + 4 + h, 0.4, 5 + h, fill);
    b.add(x + 0.6, g + 3.6 + h, 0.9, 0.35, fill);
    b.add(x - 0.5, g + 2.7 + h, 0.9, 0.35, fill);
  },
  cactus(b, x, g, look, random) {
    const h = random();
    b.add(x, g + 2.6 + h, 0.9, 3 + h, look.accent);
    b.add(x - 0.9, g + 1.4 + h, 1.1, 0.5, look.accent);
    b.add(x - 0.9, g + 2.1 + h, 0.5, 1.1, look.accent);
    b.add(x + 0.7, g + 1.1 + h, 1.1, 0.5, look.accent);
    b.add(x + 1.3, g + 1.7 + h, 0.5, 1, look.accent);
    b.add(x + 0.25, g + 2.95 + h, 0.4, 0.4, look.glow);
  },
  mushroom(b, x, g, look, random) {
    const h = random() * 2;
    b.add(x + 0.1, g + 2 + h, 0.8, 2.4 + h, look.glow);
    b.add(x - 1.2, g + 3.1 + h, 3.4, 1.4, look.accent);
    b.add(x - 0.6, g + 3.8 + h, 2.2, 1.1, look.accent);
    b.add(x - 0.7, g + 2.7 + h, 0.5, 0.5, look.glow);
    b.add(x + 0.5, g + 3.4 + h, 0.5, 0.5, look.glow);
  },
  wheat(b, x, g, look, random) {
    for (const part of [0, 0.35, 0.7]) {
      const h = random() * 0.4;
      b.add(x + part, g + 1.1 + h, 0.22, 1.4 + h, look.glow);
    }
  },
  pumpkin(b, x, g, look) {
    b.add(x - 0.1, g + 0.9, 1.3, 1.1, "#e8702a");
    b.add(x + 0.4, g + 1.2, 0.3, 0.4, look.near);
    b.add(x + 0.15, g + 0.6, 0.25, 0.25, look.sun);
    b.add(x + 0.7, g + 0.6, 0.25, 0.25, look.sun);
  },
  flower(b, x, g, look, random) {
    b.add(x + 0.4, g + 0.9, 0.2, 1.1, look.crust ?? look.near);
    b.add(x + 0.2, g + 1.3, 0.6, 0.6, random() < 0.5 ? look.accent : look.glow);
  },
  pillar(b, x, g, look, random) {
    b.add(x, g + 2 + Math.floor(random() * 3), 1, 6, look.near);
  },
  crystal(b, x, g, look, random) {
    const h = random() * 2;
    b.add(x - 0.9, g + 1.4 + h / 2, 0.8, 2 + h / 2, look.accent);
    b.add(x + 0.9, g + 1.9 + h / 2, 0.8, 2.5 + h / 2, look.accent);
    b.add(x, g + 2.8 + h, 0.9, 3.4 + h, look.accent);
    b.add(x + 0.15, g + 2.5 + h, 0.25, 1.6, look.glow);
  },
  spike(b, x, g, look, random) {
    const h = random() * 3;
    b.add(x - 0.7, g + 1.3, 2.4, 2, look.accent);
    b.add(x - 0.3, g + 2.6 + h / 2, 1.6, 3 + h / 2, look.accent);
    b.add(x + 0.1, g + 4 + h, 0.8, 4 + h, look.accent);
  },
  kelp(b, x, g, look, random) {
    const h = 3 + Math.floor(random() * 4);
    for (let i = 0; i < h; i++) b.add(x + (i % 2) * 0.35, g + i + 0.8, 0.5, 1.1, look.accent);
  },
  house(b, x, g, look) {
    b.add(x + 1.5, g + 4.1, 0.6, 1.6, look.near);
    b.add(x - 1, g + 1.9, 3.4, 2.4, look.near);
    b.add(x - 1.5, g + 2.5, 4.4, 0.8, look.accent);
    b.add(x - 0.8, g + 3.1, 3, 0.8, look.accent);
    b.add(x - 0.1, g + 3.7, 1.6, 0.8, look.accent);
    b.add(x - 0.4, g + 1.3, 0.7, 0.7, look.glow);
    b.add(x + 1.1, g + 1.3, 0.7, 0.7, look.glow);
  },
  castle(b, x, g, look, random) {
    const h = Math.floor(random() * 3);
    b.add(x - 1, g + 4 + h, 3, 6 + h, look.near);
    for (const part of [-1.3, 0, 1.3]) b.add(x + part, g + 4.8 + h, 1, 1.3, look.near);
    b.add(x + 0.2, g + 2.9 + h, 0.6, 1, look.glow);
    if (h > 0) {
      b.add(x + 0.4, g + 6.6 + h, 0.2, 2.4, look.near);
      b.add(x + 0.6, g + 6.6 + h, 1.3, 0.8, look.accent);
    }
  },
  city(b, x, g, look, random) {
    const h = 2 + Math.floor(random() * 6);
    b.add(x - 0.5, g + h, 2.4, h + 1, random() < 0.5 ? look.near : look.accent);
    for (let y = 0; y < h - 0.5; y++) {
      for (const part of [-0.1, 0.9]) {
        if (random() < 0.55) {
          b.add(x + part, g + h - y - 0.4, 0.5, 0.4, random() < 0.25 ? look.sun : look.glow);
        }
      }
    }
  },
  factory(b, x, g, look, random) {
    const h = random() * 2;
    b.add(x + 0.9, g + 4.3 + h, 1, 5 + h, look.accent);
    b.add(x + 0.7, g + 4.5 + h, 1.4, 0.5, look.near);
    b.add(x + 1.2, g + 5.6 + h, 1.6, 0.8, look.cloud);
    b.add(x + 2.1, g + 6.4 + h, 2.2, 0.9, look.cloud);
    b.add(x - 1.6, g + 2, 4.2, 2.6, look.near);
    for (const part of [-1.1, 0.1, 1.3]) b.add(x + part, g + 1.4, 0.7, 0.6, look.glow);
  },
  grave(b, x, g, look) {
    b.add(x, g + 1.4, 1, 1.8, look.accent);
    b.add(x + 0.25, g + 1, 0.5, 0.2, look.near);
  },
  tent(b, x, g, look) {
    b.add(x - 1.5, g + 0.8, 4, 1.2, look.accent);
    b.add(x - 0.9, g + 1.6, 2.8, 1.2, look.accent);
    b.add(x - 0.3, g + 2.3, 1.6, 1.2, look.accent);
    b.add(x + 0.1, g + 1.1, 0.8, 1.4, look.near);
    b.add(x + 3.1, g + 0.5, 1.2, 0.5, look.near);
    b.add(x + 3.3, g + 1.1, 0.8, 0.8, look.accent);
    b.add(x + 3.5, g + 1.5, 0.45, 0.9, look.glow);
  },
  lollipop(b, x, g, look, random) {
    const h = random() * 1.5;
    const [outside, inside] = random() < 0.5 ? [look.accent, look.glow] : [look.glow, look.accent];
    b.add(x + 0.35, g + 2.4 + h, 0.3, 2.8 + h, "#ffffff");
    b.add(x - 0.6, g + 3.7 + h, 2.2, 2.2, outside);
    b.add(x - 0.1, g + 3.2 + h, 1.2, 1.2, "#ffffff");
    b.add(x + 0.2, g + 2.9 + h, 0.6, 0.6, inside);
  },
  boat(b, x, g, look) {
    b.add(x + 0.5, g + 5, 0.3, 4.4, look.near);
    b.add(x - 1.5, g + 4.2, 1.9, 2.6, look.accent);
    b.add(x + 0.9, g + 4.6, 2.2, 3, look.accent);
    b.add(x + 0.7, g + 5.5, 1.1, 0.6, look.glow);
    b.add(x - 2.2, g + 1.3, 5.8, 0.8, "#7a4a32");
    b.add(x - 1.6, g + 0.7, 4.6, 0.9, "#7a4a32");
  },
  rocket(b, x, g, look) {
    b.add(x - 0.7, g + 1.7, 0.8, 1.7, look.glow);
    b.add(x + 1.3, g + 1.7, 0.8, 1.7, look.glow);
    b.add(x - 0.1, g + 4.6, 1.6, 4.4, look.accent);
    b.add(x + 0.2, g + 5.4, 1, 1.2, look.glow);
    b.add(x + 0.35, g + 3.8, 0.7, 0.7, look.near);
  },
};

/** How many columns the wider ones take up, to the right of their own. */
const wideness: Partial<Record<Plant, number>> = {
  house: 4,
  factory: 5,
  tent: 5,
  castle: 3,
  city: 1,
  crystal: 2,
  rocket: 3,
};

const rainbowColours = ["#ee6a6a", "#f5a65b", "#f7dd72", "#7fcf8a", "#6bb0e8", "#a58be0"];

const skies: Record<Sky, (b: Blocks, look: Look, random: Random) => void> = {
  sun: (b, look) => b.add(middle, 10.2, 2.4, 2.4, look.sun),
  "low sun": (b, look) => b.add(middle - 1.4, 10.4, 4.4, 4.4, look.sun),
  moon(b, look) {
    b.add(middle, 10.4, 2.4, 2.4, look.sun);
    b.add(middle + 0.4, 9.9, 0.6, 0.6, look.cloud, 0.5);
    b.add(middle + 1.3, 9.2, 0.7, 0.7, look.cloud, 0.5);
  },
  planet(b, look) {
    b.add(middle - 0.6, 11, 4, 4, look.sun);
    b.add(middle - 0.6, 10, 4, 0.7, look.cloud);
    b.add(middle - 2.4, 8.9, 7.6, 0.45, look.accent);
  },
  clouds(b, look) {
    b.add(12, 11, 4, 0.8, look.cloud);
    b.add(13.4, 11.7, 3.4, 0.9, look.cloud);
    b.add(20, 10, 3, 0.7, look.cloud);
    b.add(37, 10.6, 4, 0.8, look.cloud);
    b.add(3, 9.6, 3.4, 0.8, look.cloud);
  },
  "storm clouds"(b, look, random) {
    for (let x = -1; x < width; x += 4) {
      b.add(x, 14.5, 5, 2.6 + random() * 1.4, look.cloud);
      b.add(x + 1, 11.6 + random(), 3, 0.9, look.cloud);
    }
  },
  stars(b, look, random) {
    for (let i = 0; i < 70; i++) {
      const size = random() < 0.2 ? 0.26 : 0.15;
      b.add(random() * width, 5 + random() * 9, size, size, look.sun, 0.4 + random() * 0.6);
    }
  },
  aurora(b, look, random) {
    let top = 11.5;
    for (let x = 0; x < width; x++) {
      top = Math.min(12.6, Math.max(10, top + (random() - 0.5) * 1.4));
      const long = 2.5 + random() * 2;
      b.add(x, top, 0.8, long, look.sun, 0.5);
      b.add(x, top + 0.8, 0.8, long * 0.6, look.glow, 0.45);
    }
  },
  rainbow(b) {
    rainbowColours.forEach((colour, i) => {
      const r = 11 - i * 0.6;
      let d = "";
      for (let x = -r; x < r; x += 1) {
        const y = 4 + Math.sqrt(Math.max(0, r * r - (x + 0.5) ** 2)) * 0.68;
        d += `${d ? "V" : `M${24 + x} ${height}V`}${height - y}H${24 + x + 1}`;
      }
      b.path(`${d}V${height}`, colour, 0.62);
    });
  },
  rain(b, look, random) {
    for (let i = 0; i < 90; i++) {
      b.add(random() * width, 2 + random() * 10, 0.1, 0.9, look.sun, 0.35);
    }
  },
  lightning(b, look) {
    for (const x of [15, 27.6]) {
      b.add(x + 0.9, 12.4, 0.9, 1.7, look.glow);
      b.add(x, 10.9, 1.8, 0.8, look.glow);
      b.add(x, 10.6, 0.8, 1.4, look.glow);
      b.add(x - 0.8, 9.4, 1.6, 0.7, look.glow);
      b.add(x - 0.8, 9, 0.6, 2.4, look.glow);
    }
  },
  snow(b, look, random) {
    for (let i = 0; i < 60; i++) b.add(random() * width, 3 + random() * 11, 0.2, 0.2, look.sun, 0.8);
  },
  embers(b, look, random) {
    for (let i = 0; i < 36; i++) b.add(random() * width, 4 + random() * 8, 0.2, 0.2, look.glow, 0.7);
  },
  bubbles(b, look, random) {
    for (let i = 0; i < 40; i++) {
      const size = 0.15 + random() * 0.35;
      b.add(random() * width, 4 + random() * 9, size, size, look.sun, 0.45);
    }
    for (const x of [8, 19, 27, 38]) b.add(x, 14.5, 2.4, 9, look.sun, 0.07);
  },
  fish(b, look, random) {
    for (const x of [6, 15, 22, 29, 34, 42]) {
      const top = 8.6 + random() * 2.6;
      b.add(x, top, 1.4, 0.8, look.glow);
      b.add(x + 1.3, top + 0.1, 0.5, 1, look.glow);
      b.add(x + 0.25, top - 0.2, 0.2, 0.2, look.near);
    }
  },
  balloon(b, look) {
    b.add(17, 10.4, 2.6, 2.4, look.accent);
    b.add(17.8, 10.4, 0.9, 2.4, look.glow);
    b.add(17.5, 8.2, 1.6, 0.5, look.accent);
    b.add(17.9, 7.3, 0.8, 0.6, look.near);
  },
};

function islands(b: Blocks, look: Look, random: Random) {
  for (const [x, w] of [
    [2, 7],
    [13, 8],
    [24, 6],
    [32, 8],
    [42, 5],
  ]) {
    const top = 5.2 + Math.floor(random() * 3);
    const kind = look.above.includes("stars") ? "crystal" : random() < 0.35 ? "house" : "tree";
    // First, so that the island covers its roots.
    plants[kind](b, x + 1.6 + random() * (w - 4), top - 0.1, look, random);
    b.add(x + w * 0.35, top - 2, w * 0.3, 1.6, look.near);
    b.add(x + w * 0.2, top - 1, w * 0.6, 1.5, look.near);
    b.add(x, top, w, 1.5, look.near);
    b.add(x, top + 0.3, w, 0.8, look.crust ?? look.accent);
  }
}

function scene(look: Look, seed: string) {
  const random = randomFrom(seed);
  const land = look.land ?? "hills";
  const flat = land === "flat" || land === "water";
  const rugged = land === "mountains";

  const far =
    land === "volcano"
      ? volcano(random)
      : rugged
        ? mountains(random, 5, 10)
        : land === "mesa"
          ? hills(random, 7, 2, 2, 0.25)
          : land === "water"
            ? hills(random, 5, 0)
            : hills(random, 7, 1);
  const near =
    land === "mesa"
      ? hills(random, 4, 1, 1, 0.2)
      : flat
        ? hills(random, 4, 0)
        : rugged
          ? mountains(random, 3, 6)
          : hills(random, 4, 1);
  const front = hills(random, 2, 1);

  const above = new Blocks();
  for (const kind of look.above) skies[kind](above, look, random);
  if (land === "volcano") {
    above.add(middle - 3, 13.2, 7, 1.4, look.cloud);
  }

  const lava = new Blocks();
  if (land === "volcano") {
    // It fills the crater, runs over the edge and splits lower down.
    lava.add(middle - 2.4, 10.8, 5.8, 0.7, look.accent);
    lava.add(middle - 1, 10.4, 2.6, 1.4, look.accent);
    lava.add(middle - 0.2, 9.4, 1.4, 1.6, look.accent);
    lava.add(middle - 1.6, 8.1, 2.4, 1.1, look.accent);
    lava.add(middle - 2.4, 7.3, 1.4, 2.4, look.accent);
    lava.add(middle + 0.6, 8.5, 1.9, 1, look.accent);
    lava.add(middle + 1.7, 7.8, 1.1, 1.8, look.accent);
    lava.add(middle - 1.6, 10.7, 4.2, 0.3, look.glow);
    lava.add(middle + 0.2, 10.4, 0.5, 2, look.glow);
  }

  const standing = new Blocks();
  if (land === "islands") {
    islands(standing, look, random);
  } else {
    const gap = look.gap ?? 3;
    const hasSun = look.above.some((kind) => kind === "sun" || kind === "moon");
    // A few looks have only one or two things on them, which should be in view.
    for (let x = gap > 10 ? 18 : 1; x < width - 2; x++) {
      const inFrontOfSun = hasSun && gap > 0 && x > middle - 3 && x < middle + 4;
      if (gap <= 10 && (inFrontOfSun || random() >= (gap > 0 ? 0.4 : 0.85))) continue;
      const kind = look.plants[Math.floor(random() * look.plants.length)];
      const wide = wideness[kind] ?? 0;
      // Level ground, so that no hill hides half of it.
      if (wide) near.fill(near[x], Math.max(0, x - 1), x + wide);
      plants[kind](standing, x, near[x], look, random);
      x += Math.max(gap, wide);
    }
  }

  const waves = new Blocks();
  if (land === "water") {
    for (let i = 0; i < 26; i++) {
      waves.add(random() * width, 3.7 - random() * 1.6, 0.8 + random() * 1.6, 0.18, look.far);
    }
  }
  return { land, far, near, front, above, lava, standing, waves, roof: hills(random, 2, 1) };
}

/**
 * A block landscape. The same look and seed always give the same picture. Its
 * front hill has the colour of the panel below it, so it grows out of the panel.
 */
export function Landscape({ look, seed }: { look: Look; seed: string }) {
  const s = useMemo(() => scene(look, seed), [look, seed]);
  const near = (fill: string, lower?: number) => (
    <path d={outline(s.near, lower)} fill={fill} stroke={fill} />
  );
  return (
    <svg
      className="cover"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="xMidYMax slice"
      aria-hidden
    >
      <rect width={width} height={height - 1} fill={look.sky} />
      {s.above.all}
      <path d={outline(s.far)} fill={look.far} stroke={look.far} />
      {s.lava.all}
      {s.standing.all}
      {s.land !== "islands" && near(look.crust ?? look.near)}
      {s.land !== "islands" && look.crust && near(look.near, 0.7)}
      {s.waves.all}
      {s.land === "cave" && <path d={ceiling(s.roof)} fill={look.near} stroke={look.near} />}
      <FrontHill levels={s.front} />
    </svg>
  );
}

function FrontHill({ levels }: { levels: number[] }) {
  return <path className="front" d={outline(levels)} />;
}

/** Only the front hill, to lay over a picture. */
export function Foreground({ seed }: { seed: string }) {
  const levels = useMemo(() => hills(randomFrom(seed), 2, 1), [seed]);
  return (
    <svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="xMidYMax slice">
      <FrontHill levels={levels} />
    </svg>
  );
}
