export type Plant =
  | "tree"
  | "autumn"
  | "pine"
  | "festive"
  | "bare"
  | "palm"
  | "jungle"
  | "bamboo"
  | "cactus"
  | "mushroom"
  | "wheat"
  | "pumpkin"
  | "flower"
  | "pillar"
  | "crystal"
  | "spike"
  | "kelp"
  | "house"
  | "castle"
  | "city"
  | "factory"
  | "grave"
  | "tent"
  | "lollipop"
  | "boat"
  | "rocket";

export type Sky =
  | "sun"
  | "low sun"
  | "moon"
  | "planet"
  | "clouds"
  | "storm clouds"
  | "stars"
  | "aurora"
  | "rainbow"
  | "rain"
  | "lightning"
  | "snow"
  | "embers"
  | "bubbles"
  | "fish"
  | "balloon";

export interface Look {
  id: string;
  name: string;
  sky: string;
  sun: string;
  cloud: string;
  far: string;
  near: string;
  /** Leaves, roofs and other details. */
  accent: string;
  /** Windows, lights and the brightest details. */
  glow: string;
  /** A layer on top of the near hills, such as grass or snow. */
  crust?: string;
  above: Sky[];
  land?: "hills" | "mountains" | "mesa" | "flat" | "water" | "islands" | "cave" | "volcano";
  plants: Plant[];
  /** Empty columns between plants. */
  gap?: number;
}

const day: Sky[] = ["sun", "clouds"];
const night: Sky[] = ["stars", "moon"];

/** Adding a look here is enough: it can be chosen, and new packs can get it. */
export const looks: Look[] = [
  { id: "sunset", name: "Sunset", sky: "#f08a5d", sun: "#ffe08a", cloud: "#f7a97f", far: "#b65472", near: "#5e3a66", accent: "#5e3a66", glow: "#ffe08a", above: day, plants: ["tree"] },
  { id: "lagoon", name: "Lagoon", sky: "#8fd3e8", sun: "#fff3c4", cloud: "#c4eaf4", far: "#5aa6b8", near: "#2f6f7e", accent: "#2f6f7e", glow: "#fff3c4", above: day, plants: ["tree"] },
  { id: "blossom", name: "Blossom", sky: "#f7c6d4", sun: "#fff6e0", cloud: "#ffe3ea", far: "#d987a5", near: "#8a4b74", accent: "#8a4b74", glow: "#fff6e0", above: day, plants: ["tree"] },
  { id: "embers", name: "Embers", sky: "#6b2230", sun: "#ff9a47", cloud: "#8a2f3a", far: "#a33a3b", near: "#3f1824", accent: "#3f1824", glow: "#ff9a47", above: ["sun", "clouds", "embers"], plants: ["pillar"] },
  { id: "twilight", name: "Twilight", sky: "#2f2850", sun: "#ede7b0", cloud: "#423a6b", far: "#8d83b8", near: "#57497f", accent: "#57497f", glow: "#ede7b0", above: day, plants: ["pillar"] },
  { id: "snowfall", name: "Snowfall", sky: "#c9ddf0", sun: "#ffffff", cloud: "#e6f0f9", far: "#93b0cc", near: "#4f7394", accent: "#4f7394", glow: "#ffffff", above: ["sun", "clouds", "snow"], plants: ["pine"] },
  { id: "meadow", name: "Meadow", sky: "#a9dcf2", sun: "#fff0a8", cloud: "#e4f5fb", far: "#8cc98a", near: "#6b4a35", accent: "#e8637a", glow: "#ffe27a", crust: "#4f9a57", above: ["sun", "clouds", "balloon"], plants: ["flower", "flower", "tree"], gap: 1 },
  { id: "village", name: "Village", sky: "#f6c98b", sun: "#fff1c2", cloud: "#fbdfb4", far: "#a9b276", near: "#5c4a3d", accent: "#b04a3c", glow: "#ffe58f", crust: "#6f8a4a", above: day, plants: ["house", "house", "tree"], gap: 3 },
  { id: "harvest", name: "Harvest", sky: "#f3b562", sun: "#fff0b3", cloud: "#f9cf90", far: "#c9853f", near: "#7a4526", accent: "#b3492c", glow: "#ffd257", above: ["low sun", "clouds"], land: "flat", plants: ["wheat", "wheat", "wheat", "wheat", "wheat", "wheat", "wheat", "wheat", "wheat", "pumpkin", "house"], gap: 0 },
  { id: "autumn", name: "Autumn", sky: "#f4dfc0", sun: "#fffaf0", cloud: "#fbeedb", far: "#d9a066", near: "#6e3f2c", accent: "#d9582b", glow: "#f0a830", above: day, plants: ["autumn"], gap: 2 },
  { id: "festive", name: "Festive", sky: "#1d2f55", sun: "#f4f0d8", cloud: "#2e4370", far: "#54719c", near: "#24563f", accent: "#e5484d", glow: "#ffd75e", crust: "#e9f2fa", above: ["stars", "moon", "snow"], plants: ["festive", "festive", "house"], gap: 3 },
  { id: "aurora", name: "Northern lights", sky: "#12233f", sun: "#5ff0b5", cloud: "#1f3a5c", far: "#2d5577", near: "#173249", accent: "#173249", glow: "#9d7bf0", crust: "#bcd8ea", above: ["stars", "aurora"], land: "mountains", plants: ["pine"] },
  { id: "ice", name: "Ice spikes", sky: "#bfe9f5", sun: "#ffffff", cloud: "#e3f7fc", far: "#8ccfe6", near: "#4a94bd", accent: "#e8fbff", glow: "#ffffff", crust: "#e8fbff", above: day, plants: ["spike"], gap: 2 },
  { id: "peaks", name: "High peaks", sky: "#7fb2e5", sun: "#fff6d6", cloud: "#cfe3f7", far: "#6680a8", near: "#36486b", accent: "#36486b", glow: "#ffffff", crust: "#f2f7fc", above: day, land: "mountains", plants: ["pine"], gap: 5 },
  { id: "desert", name: "Desert", sky: "#8ed1d6", sun: "#fff3c9", cloud: "#bfe5e6", far: "#ecc37e", near: "#c98a4b", accent: "#3f7d56", glow: "#f2768f", above: ["sun"], land: "mesa", plants: ["cactus"], gap: 4 },
  { id: "canyon", name: "Canyon", sky: "#f9d9a6", sun: "#fffaf0", cloud: "#fdebcd", far: "#e08a55", near: "#9c3f2e", accent: "#5b7a4a", glow: "#f2b35e", crust: "#d9683f", above: day, land: "mesa", plants: ["cactus", "bare"], gap: 6 },
  { id: "beach", name: "Palm beach", sky: "#74cdee", sun: "#fff2b0", cloud: "#d3f1fb", far: "#2f9fc4", near: "#e3bd7d", accent: "#2d8a5b", glow: "#8a5a3a", above: day, land: "flat", plants: ["palm"], gap: 4 },
  { id: "sea", name: "Open sea", sky: "#b7e0ee", sun: "#fff4cf", cloud: "#e6f5fa", far: "#6fb0cc", near: "#22638c", accent: "#f4f1e6", glow: "#d9534f", above: day, land: "water", plants: ["boat"], gap: 14 },
  { id: "reef", name: "Deep sea", sky: "#0f4c75", sun: "#a7ecff", cloud: "#1a638f", far: "#1b6f95", near: "#0b2f52", accent: "#2fae8f", glow: "#ff8f6b", above: ["bubbles", "fish"], plants: ["kelp", "kelp", "crystal"], gap: 1 },
  { id: "jungle", name: "Jungle", sky: "#d3ecb0", sun: "#fdfbd8", cloud: "#e7f6d0", far: "#7fbf6b", near: "#2d5a3b", accent: "#2f7d46", glow: "#f0b83c", above: day, plants: ["jungle"], gap: 2 },
  { id: "bamboo", name: "Bamboo grove", sky: "#e3efc9", sun: "#ffffff", cloud: "#f3f9e6", far: "#a9cf86", near: "#4f7f45", accent: "#7fb84f", glow: "#c9e07a", above: ["low sun"], plants: ["bamboo"], gap: 0 },
  { id: "swamp", name: "Swamp", sky: "#8fa88a", sun: "#dfe8b8", cloud: "#a9bda2", far: "#5f7d63", near: "#2f4438", accent: "#456b4b", glow: "#c7e06a", above: ["low sun", "clouds"], land: "water", plants: ["jungle", "bare"], gap: 4 },
  { id: "mushrooms", name: "Mushrooms", sky: "#cdb7e6", sun: "#fff3dc", cloud: "#e2d4f2", far: "#a487c4", near: "#5b4472", accent: "#dd4f5e", glow: "#fff1e0", above: day, plants: ["mushroom"], gap: 3 },
  { id: "candy", name: "Candy land", sky: "#ffd1e6", sun: "#fff7b8", cloud: "#ffffff", far: "#ff9cc4", near: "#8d5bb5", accent: "#ff5c93", glow: "#7fe3e0", crust: "#fff0f7", above: ["clouds", "rainbow"], plants: ["lollipop"], gap: 2 },
  { id: "rainbow", name: "After the rain", sky: "#9ccbe8", sun: "#fff3bf", cloud: "#f1f8fc", far: "#74b58e", near: "#356b58", accent: "#4d9468", glow: "#ffe27a", crust: "#4d9468", above: ["rainbow", "clouds"], plants: ["tree"], gap: 5 },
  { id: "storm", name: "Thunderstorm", sky: "#566684", sun: "#fff3a6", cloud: "#7d8cab", far: "#3b4964", near: "#1c2536", accent: "#1c2536", glow: "#ffe45e", above: ["storm clouds", "rain", "lightning"], plants: ["pine"] },
  { id: "midnight", name: "Midnight forest", sky: "#141b3c", sun: "#f3f0dc", cloud: "#232c56", far: "#2c3a6e", near: "#0d142d", accent: "#0d142d", glow: "#ffd97a", above: night, plants: ["pine", "tree"], gap: 1 },
  { id: "camp", name: "Campfire", sky: "#23305c", sun: "#fbf3cf", cloud: "#344479", far: "#3f5287", near: "#1c2a3a", accent: "#e0793f", glow: "#ffc24d", above: night, plants: ["tent", "pine", "pine"], gap: 3 },
  { id: "haunted", name: "Haunted", sky: "#3a2350", sun: "#f2c14e", cloud: "#523469", far: "#5f3f7a", near: "#1d1029", accent: "#8a7a9c", glow: "#9be564", above: ["low sun", "clouds"], plants: ["bare", "grave", "grave", "pumpkin"], gap: 2 },
  { id: "castle", name: "Castle", sky: "#e9b7a4", sun: "#fff2dd", cloud: "#f4d3c6", far: "#a37a95", near: "#4c3a5e", accent: "#b8434f", glow: "#ffdf8a", above: day, plants: ["castle"], gap: 3 },
  { id: "city", name: "City lights", sky: "#1b1442", sun: "#ff5fa2", cloud: "#33246b", far: "#4b2f8f", near: "#120c2e", accent: "#22185a", glow: "#5ff2e6", above: ["stars", "low sun"], land: "flat", plants: ["city"], gap: 0 },
  { id: "factory", name: "Factory", sky: "#d8c19c", sun: "#fff0cf", cloud: "#b9a285", far: "#a37f5b", near: "#4a3a34", accent: "#a5532f", glow: "#ffcf66", above: ["sun"], land: "flat", plants: ["factory"], gap: 3 },
  { id: "crystals", name: "Crystal cave", sky: "#2a1c47", sun: "#d8b4ff", cloud: "#3b2a60", far: "#46306f", near: "#180f2c", accent: "#b06cf0", glow: "#f0d4ff", above: [], land: "cave", plants: ["crystal"], gap: 2 },
  { id: "glowcave", name: "Glow cave", sky: "#0f3438", sun: "#8ff0c8", cloud: "#17474b", far: "#1b5552", near: "#081c21", accent: "#3fd0a0", glow: "#d6ffd0", above: ["embers"], land: "cave", plants: ["mushroom", "kelp"], gap: 2 },
  { id: "volcano", name: "Volcano", sky: "#4a2436", sun: "#ff8b3d", cloud: "#6b3547", far: "#6e3340", near: "#25131e", accent: "#ff6a2b", glow: "#ffc04a", above: ["storm clouds", "embers"], land: "volcano", plants: ["bare"], gap: 6 },
  { id: "islands", name: "Sky islands", sky: "#a5d8f3", sun: "#fff5cc", cloud: "#eef9fe", far: "#cfeaf7", near: "#7a5a48", accent: "#4fa264", glow: "#ffe27a", crust: "#5fb36c", above: day, land: "islands", plants: [] },
  { id: "void", name: "The void", sky: "#100c1f", sun: "#e8dcff", cloud: "#1d1636", far: "#1d1636", near: "#3a2f5c", accent: "#8f6fe0", glow: "#d9c2ff", crust: "#c9c08f", above: ["stars"], land: "islands", plants: [] },
  { id: "space", name: "Outer space", sky: "#0b1030", sun: "#f2a65a", cloud: "#c9784a", far: "#3b4270", near: "#8a90b5", accent: "#e8ecf8", glow: "#ff5d5d", above: ["stars", "planet"], plants: ["rocket"], gap: 13 },
];
