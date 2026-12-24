import { useEffect, useState } from "react";
import { deletePack, type Pack } from "../api";
import { downloads } from "../downloads/downloads";
import { Dialog } from "../ui";
import { library } from "./api";
import { whatGoes } from "./words";

/** Asks first, because the player's worlds are in the pack too. */
export function DeletePack(props: {
  pack: Pack;
  onDeleted: () => void;
  onError: (error: unknown) => void;
  onClose: () => void;
}) {
  const { pack, onClose } = props;
  const [worlds, setWorlds] = useState<number>();
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    // Without the number it still says that worlds go along.
    library().then((all) => setWorlds(all[pack.id]?.worlds), () => {});
  }, [pack.id]);

  async function remove() {
    setBusy(true);
    try {
      await downloads.cancelAll(pack.id);
      await deletePack(pack.id);
      onClose();
      props.onDeleted();
    } catch (error) {
      onClose();
      props.onError(error);
    }
  }

  return (
    <Dialog title={`Delete ${pack.name}?`} onClose={() => !busy && onClose()}>
      <p>{whatGoes(worlds)}</p>
      <p>You can get it back until you empty the Recycle Bin.</p>
      <div className="buttons">
        <button disabled={busy} onClick={onClose}>
          Cancel
        </button>
        <button className="danger" disabled={busy} onClick={() => void remove()}>
          {busy ? "Deleting…" : "Delete pack"}
        </button>
      </div>
    </Dialog>
  );
}
