import { useSyncExternalStore } from "react";
import { packPicture, removePackPicture, setPackPicture } from "./api";

const MAX_WIDTH = 1920;
const ICON_SIZE = 128;

/** Pictures by pack, shared by every place that shows them. Null means none. */
const pictures = new Map<string, string | null>();
const listeners = new Set<() => void>();

function keep(id: string, picture: string | null) {
  pictures.set(id, picture);
  for (const listener of listeners) listener();
}

async function load(id: string) {
  pictures.set(id, null);
  // Without its picture, a pack shows its landscape.
  const picture = await packPicture(id).catch(() => null);
  if (picture) keep(id, `data:image/jpeg;base64,${picture}`);
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** The picture the player gave this pack, as an address for an image. */
export function usePicture(id: string) {
  return useSyncExternalStore(subscribe, () => {
    if (!pictures.has(id)) void load(id);
    return pictures.get(id) ?? null;
  });
}

function draw(image: ImageBitmap, width: number, height: number, type: string) {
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

export async function changePicture(id: string, file: Blob) {
  const image = await createImageBitmap(file).catch(() => {
    throw new Error("That file isn't a picture");
  });
  const width = Math.min(image.width, MAX_WIDTH);
  const height = Math.max(1, Math.round((image.height * width) / image.width));
  const picture = draw(image, width, height, "image/jpeg");
  const icon = draw(image, ICON_SIZE, ICON_SIZE, "image/png");
  await setPackPicture(id, picture.split(",")[1], icon.split(",")[1]);
  keep(id, picture);
}

export async function removePicture(id: string) {
  await removePackPicture(id);
  keep(id, null);
}
