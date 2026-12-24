import { useSyncExternalStore } from "react";
import { drawLandscape } from "../covers/drawLandscape";
import type { Look } from "../covers/looks";
import {
  type PackCover,
  packCover,
  ownPicture,
  packPicture,
  removePackPicture,
  setPackCover,
  setPackPicture,
} from "./api";

const MAX_WIDTH = 1920;
const ICON_SIZE = 128;

/** What the player chose for a pack. With neither, its landscape is automatic. */
export interface Art {
  /** An address for an image. */
  picture: string | null;
  cover: PackCover | null;
}

/** By pack, and shared by every place that shows it. Null while it loads. */
const arts = new Map<string, Art | null>();
const listeners = new Set<() => void>();

function keep(id: string, art: Art) {
  arts.set(id, art);
  for (const listener of listeners) listener();
}

async function load(id: string) {
  arts.set(id, null);
  // If these can't be read, a pack still has its automatic landscape.
  const [picture, cover] = await Promise.all([
    packPicture(id).catch(() => null),
    packCover(id).catch(() => null),
  ]);
  keep(id, { picture: picture && `data:image/jpeg;base64,${picture}`, cover });
  // Without a connection, a modpack gets its own picture another time.
  if (!picture && !cover) await giveOwnPicture(id).catch(() => {});
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export function useArt(id: string) {
  return useSyncExternalStore(subscribe, () => {
    if (!arts.has(id)) void load(id);
    return arts.get(id) ?? null;
  });
}

function draw(image: ImageBitmap | HTMLImageElement, width: number, height: number, type: string) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d")!;
  // Fills the canvas, and cuts off what sticks out.
  const scale = Math.max(width / image.width, height / image.height);
  const [w, h] = [image.width * scale, image.height * scale];
  context.drawImage(image, (width - w) / 2, (height - h) / 2, w, h);
  return canvas.toDataURL(type, 0.88);
}

const MODPACK_WIDTH = 1600;
const MODPACK_HEIGHT = 680;

/** Gives a pack from Modrinth the picture it has there, unless the player chose something. */
async function giveOwnPicture(id: string) {
  const own = await ownPicture(id);
  if (!own) return;
  const read = async (data: string) => {
    const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
    return createImageBitmap(new Blob([bytes]));
  };
  const icon = await read(own.icon);
  const behind = own.behind ? await read(own.behind).catch(() => null) : null;
  const picture = drawModpack(icon, behind);
  const now = arts.get(id);
  if (now?.picture || now?.cover) return;
  const small = draw(icon, ICON_SIZE, ICON_SIZE, "image/png");
  await setPackPicture(id, picture.split(",")[1], small.split(",")[1]);
  keep(id, { picture, cover: null });
}

/**
 * The icon in the middle, where every size of the picture shows it, on a picture from the
 * gallery or on its own colours.
 */
function drawModpack(icon: ImageBitmap, behind: ImageBitmap | null) {
  const canvas = document.createElement("canvas");
  canvas.width = MODPACK_WIDTH;
  canvas.height = MODPACK_HEIGHT;
  const context = canvas.getContext("2d")!;
  const back = behind ?? icon;
  // A little larger than the canvas, because a blur fades out at the edges.
  const scale = 1.12 * Math.max(MODPACK_WIDTH / back.width, MODPACK_HEIGHT / back.height);
  const [w, h] = [back.width * scale, back.height * scale];
  context.fillStyle = "#16292d";
  context.fillRect(0, 0, MODPACK_WIDTH, MODPACK_HEIGHT);
  context.filter = behind ? "blur(5px) brightness(0.8)" : "blur(50px) brightness(0.7)";
  context.drawImage(back, (MODPACK_WIDTH - w) / 2, (MODPACK_HEIGHT - h) / 2, w, h);
  context.filter = "none";

  const size = 0.46 * MODPACK_HEIGHT;
  const [x, y] = [(MODPACK_WIDTH - size) / 2, 0.44 * MODPACK_HEIGHT - size / 2];
  context.save();
  context.beginPath();
  context.roundRect(x, y, size, size, 0.2 * size);
  context.clip();
  context.imageSmoothingQuality = "high";
  context.drawImage(icon, x, y, size, size);
  context.restore();
  return canvas.toDataURL("image/jpeg", 0.88);
}

export async function changePicture(id: string, file: Blob) {
  const image = await createImageBitmap(file).catch(() => {
    throw new Error("That file isn't a picture");
  });
  const width = Math.min(image.width, MAX_WIDTH);
  const height = Math.max(1, Math.round((image.height * width) / image.width));
  const picture = draw(image, width, height, "image/jpeg");
  const icon = draw(image, ICON_SIZE, ICON_SIZE, "image/png");
  await setPackPicture(id, picture.split(",")[1], icon.split(",")[1]);
  keep(id, { picture, cover: null });
}

export async function removePicture(id: string) {
  await removePackPicture(id);
  keep(id, { picture: null, cover: null });
}

export async function changeCover(id: string, look: Look, seed: number) {
  const cover = { look: look.id, seed };
  const image = await drawLandscape(look, seedFor(id, cover), ICON_SIZE);
  await setPackCover(id, cover, draw(image, ICON_SIZE, ICON_SIZE, "image/png").split(",")[1]);
  keep(id, { picture: null, cover });
}

/** Every pack has its own hills, also when two packs have the same look. */
export function seedFor(id: string, { look, seed }: PackCover) {
  return `${id} ${look} ${seed}`;
}
