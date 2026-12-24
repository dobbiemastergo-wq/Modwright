import { useEffect, useState } from "react";
import * as api from "./api";

export const loaderChoices: { loader: api.Loader; hint: string }[] = [
  { loader: "fabric", hint: "Light and quick to update" },
  { loader: "neoforge", hint: "Many big content mods" },
  { loader: "forge", hint: "Best for older versions" },
  { loader: "quilt", hint: "Runs most Fabric mods too" },
  { loader: "vanilla", hint: "Just the game, without mods" },
];

/** Which mod loaders a Minecraft version has, and the one to use there. */
export function useLoaders(minecraft: string, picked: api.Loader) {
  const [found, setFound] = useState<{ minecraft: string; loaders: api.Loader[] } | null>(null);

  useEffect(() => {
    if (!minecraft) return;
    let current = true;
    const show = (loaders: api.Loader[]) => current && setFound({ minecraft, loaders });
    // If this can't be checked, creating the pack still explains what is wrong.
    api.availableLoaders(minecraft).then(show, () => show(loaderChoices.map((c) => c.loader)));
    return () => {
      current = false;
    };
  }, [minecraft]);

  // Nothing while the answer for this Minecraft version is on its way.
  const loaders = found?.minecraft === minecraft ? found.loaders : null;
  const exists = (loader: api.Loader) =>
    loader === "vanilla" || !loaders || loaders.includes(loader);
  // What the player picked comes back when they choose a version that has it.
  const loader = exists(picked) ? picked : (loaderChoices.find((c) => exists(c.loader))?.loader ?? picked);
  const checking = minecraft !== "" && !loaders && loader !== "vanilla";
  return { loader, exists, checking };
}
