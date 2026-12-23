import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { Landscape } from "./Landscape";
import type { Look } from "./looks";

/** A landscape as an image, for places outside the page. */
export async function drawLandscape(look: Look, seed: string, size: number) {
  const holder = document.createElement("div");
  const root = createRoot(holder);
  flushSync(() => root.render(<Landscape look={look} seed={seed} />));
  const svg = holder.querySelector("svg")!;
  // The page's styles don't reach an image, so it needs these itself.
  svg.setAttribute("width", String(size));
  svg.setAttribute("height", String(size));
  svg.setAttribute("stroke-width", "0.36");
  svg.setAttribute("stroke-linejoin", "round");
  const front = svg.querySelector(".front")!;
  front.setAttribute("fill", look.near);
  front.setAttribute("stroke", look.near);
  const image = new Image();
  image.src = `data:image/svg+xml,${encodeURIComponent(new XMLSerializer().serializeToString(svg))}`;
  root.unmount();
  await image.decode();
  return image;
}
