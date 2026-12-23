import { automaticLook, Foreground, Landscape } from "./covers/Landscape";
import { looks } from "./covers/looks";
import { type Art, seedFor, useArt } from "./settings/pictures";
import "./settings/settings.css";

/** The look the player chose for a pack, or else the one it gets by itself. */
export function chosenLook(id: string, art: Art | null) {
  const look = looks.find((l) => l.id === art?.cover?.look);
  return look
    ? { look, seed: art?.cover?.seed ?? 0 }
    : { look: automaticLook(looks, id), seed: 0 };
}

/** A pack's landscape or picture. Either way it grows out of the panel below it. */
export function Cover({ id }: { id: string }) {
  const art = useArt(id);
  // Shows nothing for a moment, instead of a landscape that then changes.
  if (!art) return <div className="cover" />;
  if (art.picture) {
    return (
      <div className="cover picture" aria-hidden>
        <img src={art.picture} alt="" />
        <Foreground seed={id} />
      </div>
    );
  }
  const { look, seed } = chosenLook(id, art);
  return <Landscape look={look} seed={seedFor(id, { look: look.id, seed })} />;
}
