import type { Arms } from "./api";
import { type Layer, layout, type PartName, SIZE, type Spot, spotsOf } from "./layout";
import type { Pixels } from "./pixels";
import { themeColour } from "./scene";

const labels: Record<PartName, string> = {
  head: "Head",
  body: "Body",
  rightArm: "R arm",
  leftArm: "L arm",
  rightLeg: "R leg",
  leftLeg: "L leg",
};
/** Screen pixels per skin pixel in the canvas itself; CSS scales the result. */
const SCALE = 16;

/** Draws the skin image itself, with the layer that isn't being painted faded. */
export function drawFlat(
  canvas: HTMLCanvasElement,
  pixels: Pixels,
  arms: Arms,
  layer: Layer,
  grid: boolean,
  marked: Spot | undefined,
) {
  canvas.width = canvas.height = SIZE * SCALE;
  const context = canvas.getContext("2d")!;
  const [back, raised] = [themeColour("--back"), themeColour("--raised")];
  for (const spot of spotsOf(arms)) {
    if (!spot) continue;
    const x = (spot.index % SIZE) * SCALE;
    const y = Math.floor(spot.index / SIZE) * SCALE;
    const at = spot.index * 4;
    context.globalAlpha = spot.part.layer === layer ? 1 : 0.2;
    context.fillStyle = raised;
    context.fillRect(x, y, SCALE, SCALE);
    context.fillStyle = back;
    context.fillRect(x, y, SCALE / 2, SCALE / 2);
    context.fillRect(x + SCALE / 2, y + SCALE / 2, SCALE / 2, SCALE / 2);
    context.fillStyle = `rgb(${pixels[at]} ${pixels[at + 1]} ${pixels[at + 2]} / ${pixels[at + 3] / 255})`;
    context.fillRect(x, y, SCALE, SCALE);
    if (grid && spot.part.layer === layer) {
      context.strokeStyle = "rgb(0 0 0 / 0.22)";
      context.strokeRect(x + 0.5, y + 0.5, SCALE, SCALE);
    }
  }
  context.textAlign = "center";
  context.textBaseline = "middle";
  context.lineWidth = 2;
  for (const part of layout(arms)) {
    context.globalAlpha = part.layer === layer ? 1 : 0.35;
    context.strokeStyle = themeColour("--muted");
    for (const { x, y, w, h } of part.faces) {
      context.strokeRect(x * SCALE, y * SCALE, w * SCALE, h * SCALE);
    }
    // The corner left of the top face is never used, so the name fits there.
    const [top, , right] = part.faces;
    context.font = `600 ${part.name === "head" ? 26 : 20}px "Rubik Variable", "Segoe UI", sans-serif`;
    context.fillStyle = themeColour("--text");
    context.fillText(
      labels[part.name],
      (right.x + right.w / 2) * SCALE,
      (top.y + top.h / 2) * SCALE,
    );
  }
  context.globalAlpha = 1;
  if (marked) {
    context.strokeStyle = themeColour("--accent");
    context.lineWidth = 3;
    const y = Math.floor(marked.index / SIZE);
    context.strokeRect((marked.index % SIZE) * SCALE, y * SCALE, SCALE, SCALE);
  }
}

export function pickFlat(
  canvas: HTMLCanvasElement,
  clientX: number,
  clientY: number,
  arms: Arms,
  layer: Layer,
): Spot | undefined {
  const area = canvas.getBoundingClientRect();
  const x = Math.floor(((clientX - area.left) / area.width) * SIZE);
  const y = Math.floor(((clientY - area.top) / area.height) * SIZE);
  if (x < 0 || y < 0 || x >= SIZE || y >= SIZE) return undefined;
  const spot = spotsOf(arms)[y * SIZE + x];
  return spot?.part.layer === layer ? spot : undefined;
}
