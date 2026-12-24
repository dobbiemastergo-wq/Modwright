import { Glyph } from "../icons";
import type { Item } from "./api";
import { changeFavourite, useFavourites } from "./favourites";
import "./favourites.css";

/** Makes something a favourite, or not any more. */
export function Heart({ item, onError }: { item: Item; onError: (error: unknown) => void }) {
  const { project_id, kind, title, icon_url } = item;
  const on = useFavourites().some((f) => f.project_id === project_id);
  return (
    <button
      className="heart"
      aria-pressed={on}
      aria-label={`Favourite ${title}`}
      title={on ? "One of your favourites" : "Add to your favourites"}
      onClick={() => changeFavourite({ project_id, kind, title, icon_url }, !on).catch(onError)}
    >
      <Glyph name="heart" />
    </button>
  );
}
