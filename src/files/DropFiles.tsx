import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState } from "react";
import type { Pack } from "../api";
import { Glyph } from "../icons";
import "./files.css";

/** Lets the player drag files from a folder onto the window. */
export function DropFiles({ pack, onDrop }: { pack: Pack; onDrop: (files: string[]) => void }) {
  const [over, setOver] = useState(false);
  const drop = useRef(onDrop);
  drop.current = onDrop;

  useEffect(() => {
    // Windows gives the real paths only to the app, not to the page.
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "over") return;
      // A question on top of the pack has to be answered first.
      const free = !document.querySelector("dialog[open]");
      setOver(payload.type === "enter" && free && payload.paths.length > 0);
      if (payload.type === "drop" && free && payload.paths.length) drop.current(payload.paths);
    });
    return () => void listening.then((stop) => stop());
  }, []);

  return (
    over && (
      <div className="drop-files">
        <p>
          <Glyph name="import" />
          Drop to add to {pack.name}
        </p>
      </div>
    )
  );
}
