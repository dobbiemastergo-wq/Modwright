import { useEffect, useState } from "react";
import type { Pack } from "./api";
import { checkMemory, type MemoryCheck } from "./settings/api";
import { Dialog, Status } from "./ui";

const CHECK_EVERY = 2000;
const gb = (bytes: number) => `${(bytes / 1024 ** 3).toFixed(1)} GB`;

/** Before playing, when the PC has too little free memory. Follows what happens to it. */
export function LowMemory(props: {
  pack: Pack;
  memory: MemoryCheck;
  onPlay: () => void;
  onClose: () => void;
}) {
  const { pack } = props;
  const [memory, setMemory] = useState(props.memory);
  useEffect(() => {
    const look = () => void checkMemory(pack.id).then(setMemory, () => {});
    const timer = setInterval(look, CHECK_EVERY);
    return () => clearInterval(timer);
  }, [pack.id]);

  return (
    <Dialog title="Your PC is low on memory" onClose={props.onClose}>
      <p>
        {pack.name} may use {memory.needs} GB, so it can be slow or crash now. Close programs you
        don't need, such as your browser.
      </p>
      <p className="free-memory" role="status">
        <Status
          kind={memory.enough ? "safe" : "careful"}
          text={memory.enough ? `${gb(memory.free)} free, which is enough` : `${gb(memory.free)} free`}
        />
      </p>
      <div className="buttons">
        <button onClick={props.onClose}>Cancel</button>
        <button className="primary" onClick={props.onPlay}>
          {memory.enough ? "Play now" : "Play anyway"}
        </button>
      </div>
    </Dialog>
  );
}
