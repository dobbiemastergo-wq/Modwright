import { useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { downloads } from "../downloads/downloads";
import { Dialog } from "../ui";
import * as api from "./api";

const list = (names: string[]) =>
  names.length < 2 ? names.join() : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`;

/** Adds downloaded maps to a pack, from files that may also be something else. */
export function useMaps(props: {
  pack: Pack;
  /** Gets the files that aren't maps. */
  onOthers: (files: string[]) => void;
  /** What a notice offers when a map is in the pack. */
  action?: Notice["action"];
  onAdded: () => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack, onNotice, onError } = props;
  /** Has a map from a newer Minecraft, so the player has to say yes first. */
  const [asking, setAsking] = useState<api.Sorted | null>(null);

  function add({ maps, refused }: api.Sorted) {
    const names = list(maps.flatMap((map) => map.names));
    downloads.run({
      label: `Adding ${names}`,
      pack,
      work: async (onStep) => {
        const added: string[] = [];
        for (const map of maps) added.push(...(await api.addMap(pack.id, map.path, onStep)));
        return added;
      },
      done: (added) => {
        const text = `${list(added)} ${added.length === 1 ? "is" : "are"} in the worlds of ${pack.name}.`;
        onNotice({
          text: [text, ...refused].join(" "),
          stay: refused.length > 0,
          action: props.action,
        });
        props.onAdded();
      },
    });
  }

  function take(sorted: api.Sorted) {
    if (sorted.others.length) props.onOthers(sorted.others);
    if (sorted.maps.some((map) => map.newer)) setAsking(sorted);
    else if (sorted.maps.length) add(sorted);
    else if (sorted.refused.length) onNotice({ text: sorted.refused.join(" "), bad: true });
  }

  const newer = asking?.maps.find((map) => map.newer);
  const question = asking && newer && (
    <Dialog title={`Add ${list(newer.names)}?`} onClose={() => setAsking(null)}>
      <p>
        This map was last played in Minecraft {newer.newer}, and {pack.name} uses{" "}
        {pack.minecraft}. An older Minecraft can refuse the map or break it. The file you
        downloaded stays as it is.
      </p>
      <div className="buttons">
        <button onClick={() => setAsking(null)}>Cancel</button>
        <button
          className="primary"
          onClick={() => {
            setAsking(null);
            add(asking);
          }}
        >
          Add anyway
        </button>
      </div>
    </Dialog>
  );

  return {
    question,
    drop: (files: string[]) => void api.sortMaps(pack.id, files).then(take, onError),
    choose: () =>
      void api.chooseMaps(pack.id).then((sorted) => {
        if (!sorted) return;
        const none = sorted.others.map(
          (path) => `${path.split(/[\\/]/).at(-1)} has no world in it.`,
        );
        take({ ...sorted, others: [], refused: [...sorted.refused, ...none] });
      }, onError),
  };
}
