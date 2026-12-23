import { type ReactElement, useMemo } from "react";
import { usePicture } from "./settings/pictures";
import "./settings/settings.css";

interface Palette {
  sky: string;
  sun: string;
  cloud: string;
  far: string;
  near: string;
  growth: "tree" | "pine" | "pillar";
}

const palettes: Palette[] = [
  { sky: "#f08a5d", sun: "#ffe08a", cloud: "#f7a97f", far: "#b65472", near: "#5e3a66", growth: "tree" },
  { sky: "#8fd3e8", sun: "#fff3c4", cloud: "#c4eaf4", far: "#5aa6b8", near: "#2f6f7e", growth: "tree" },
  { sky: "#f7c6d4", sun: "#fff6e0", cloud: "#ffe3ea", far: "#d987a5", near: "#8a4b74", growth: "tree" },
  { sky: "#6b2230", sun: "#ff9a47", cloud: "#8a2f3a", far: "#a33a3b", near: "#3f1824", growth: "pillar" },
  { sky: "#2f2850", sun: "#ede7b0", cloud: "#423a6b", far: "#8d83b8", near: "#57497f", growth: "pillar" },
  { sky: "#c9ddf0", sun: "#ffffff", cloud: "#e6f0f9", far: "#93b0cc", near: "#4f7394", growth: "pine" },
];

// The scene is measured in blocks. Every size crops this one picture around its
// bottom centre, so a pack looks the same on its card and on its own page.
const width = 48;
const height = 14;
const sunAt = 26;

/** Random numbers that are always the same for the same text. */
function randomFrom(text: string) {
  let state = 0;
  for (const c of text) state = (Math.imul(state, 31) + c.charCodeAt(0)) >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

/** Hill heights, one per column, that stay within `spread` of `middle`. */
function hills(random: () => number, middle: number, spread: number) {
  let level = middle;
  return Array.from({ length: width }, () => {
    if (random() < 0.55) level += random() < 0.5 ? -1 : 1;
    level = Math.min(middle + spread, Math.max(middle - spread, level));
    return level;
  });
}

function outline(levels: number[]) {
  const steps = levels.map((level, x) => `V${height - level}H${x + 1}`).join("");
  return `M-1 ${height + 1}V${height - levels[0]}H0${steps}H${width + 1}V${height + 1}Z`;
}

function block(x: number, top: number, w: number, h: number, fill: string) {
  return <rect key={`${x} ${top}`} x={x} y={height - top} width={w} height={h} rx={0.22} fill={fill} />;
}

function growth(kind: Palette["growth"], x: number, ground: number, extra: number, fill: string) {
  switch (kind) {
    case "tree":
      return [
        block(x + 0.3, ground + 2, 0.4, 2.2, fill),
        block(x - 1, ground + 3.6, 3, 1.6, fill),
        block(x - 0.5, ground + 4.5, 2, 1.3, fill),
      ];
    case "pine":
      return [
        block(x - 1, ground + 1.7, 3, 1, fill),
        block(x - 0.5, ground + 2.8, 2, 1.4, fill),
        block(x, ground + 3.8, 1, 1.4, fill),
      ];
    case "pillar":
      return [block(x, ground + 2 + extra, 1, 6, fill)];
  }
}

function scene(id: string) {
  const random = randomFrom(id);
  const palette = palettes[Math.floor(random() * palettes.length)];
  const far = hills(random, 7, 1);
  const near = hills(random, 4, 1);
  const front = hills(random, 2, 1);

  const plants: ReactElement[] = [];
  for (let x = 1; x < width - 2; x++) {
    const inFrontOfSun = x > sunAt - 3 && x < sunAt + 4;
    if (inFrontOfSun || random() >= 0.3) continue;
    plants.push(...growth(palette.growth, x, near[x], Math.floor(random() * 3), palette.near));
    x += 3;
  }
  return { palette, far: outline(far), near: outline(near), front: outline(front), plants };
}

/**
 * A landscape that belongs to one pack. Its front hill has the colour of the
 * panel below it, so the picture grows out of the panel. If the player gave the
 * pack a picture, that is behind the hill instead.
 */
export function Cover({ id }: { id: string }) {
  const { palette, far, near, front, plants } = useMemo(() => scene(id), [id]);
  const picture = usePicture(id);
  if (picture) {
    return (
      <div className="cover picture" aria-hidden>
        <img src={picture} alt="" />
        <svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="xMidYMax slice">
          <path className="front" d={front} />
        </svg>
      </div>
    );
  }
  return (
    <svg
      className="cover"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="xMidYMax slice"
      aria-hidden
    >
      <rect width={width} height={height - 1} fill={palette.sky} />
      {block(sunAt, 10.2, 2.4, 2.4, palette.sun)}
      {block(12, 11, 4, 0.8, palette.cloud)}
      {block(13.4, 11.7, 3.4, 0.9, palette.cloud)}
      {block(20, 10, 3, 0.7, palette.cloud)}
      {block(37, 10.6, 4, 0.8, palette.cloud)}
      <path d={far} fill={palette.far} stroke={palette.far} />
      {plants}
      <path d={near} fill={palette.near} stroke={palette.near} />
      <path className="front" d={front} />
    </svg>
  );
}
