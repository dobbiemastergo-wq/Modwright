import { seedFor } from "../settings/pictures";
import { Dialog } from "../ui";
import { Landscape } from "./Landscape";
import { type Look, looks } from "./looks";
import "./covers.css";

/** Shows every look, with the hills this pack would get. */
export function ChooseLandscape(props: {
  id: string;
  chosen: Look | null;
  onChoose: (look: Look) => void;
  onClose: () => void;
}) {
  return (
    <Dialog title="Choose a landscape" onClose={props.onClose}>
      <div className="looks">
        {looks.map((look) => (
          <button
            key={look.id}
            aria-pressed={look === props.chosen}
            onClick={() => props.onChoose(look)}
          >
            <Landscape look={look} seed={seedFor(props.id, { look: look.id, seed: 0 })} />
            {look.name}
          </button>
        ))}
      </div>
      <div className="buttons">
        <button onClick={props.onClose}>Cancel</button>
      </div>
    </Dialog>
  );
}
